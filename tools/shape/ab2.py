#!/usr/bin/env python3
"""Interleaved cycles-per-node comparison of rustduck builds (x86-64 Linux, stdlib only).

  ab.py build SRC OUT [--rustflags "..."]   build SRC (a clean checkout) into OUT/native and OUT/v3
  ab.py run --main DIR name=DIR[:Option=Value] ... [--rounds 40] [--paths avx512,avx2] [--json F]
         [--quiet-only]

`run` first checks every build (default bench nodes, HCE and NNUE evalhash, reported SIMD path)
against main and refuses to time one that differs. All builds, plus a byte-identical copy of main
("dup"), then stay loaded in one slot and take turns, in random order, at one `bench 13`; user-mode
cycles are read around each command, so startup is not counted. Every 2 rounds the slot is given
up, and all processes restart from new copies of their binaries under equal-length paths. That
matters: a copy keeps its physical pages in the page cache, and on an idle machine two copies of
one binary then differed by a steady 0.5% however many rounds were run.

Change = build over main and dup pooled; negative = faster.
  mean   all runs, paired by round, t interval over 2-round blocks (placement is per block, so
         rounds are not independent). The number to quote from a --quiet-only run.
  fast   mean of the faster half of each build's runs, bootstrap interval over blocks. The better
         one when other load is running (contention only ever adds cycles).
dup is dup over main: the control. Trust nothing smaller than the dup row's |change| + interval.
WSL2 warning: vCPUs float over physical cores, so pinning does not isolate a run from other load.
--quiet-only takes both slots and keeps a run only if the other cpus were under 0.3 busy in total,
waiting for such moments (gives up after 8 minutes per block). Use it for any claim under ~3%.
"""
import argparse, ctypes, json, math, os, random, re, shutil, statistics, struct, subprocess, sys, time

BASE = os.path.expanduser("~/agent-runs/speed")
PATHS = {"avx512": ("native", {}), "avx2": ("v3", {"RUSTDUCK_NO_AVX512": "1", "RUSTDUCK_NO_VNNI": "1"})}
BLOCK = 2  # rounds per slot call


def environment(path):
    env = {k: v for k, v in os.environ.items() if not k.startswith(("RUSTDUCK_", "RUSTFISH_"))}
    return {**env, **PATHS[path][1]}


def engine(binary, path, commands):
    r = subprocess.run([binary], input=commands + "\nquit\n", env=environment(path), capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"{binary}: exit {r.returncode}\n{r.stderr[-800:]}")
    return r.stdout


def field(name, text):
    m = re.search(rf"^{re.escape(name)}\s*: (\S+)", text, re.M)
    return m.group(1) if m else sys.exit(f"no '{name}' in engine output")


def signature(binary, path):
    out = engine(binary, path, "bench\nevalhash")
    return tuple(field(n, out) for n in ("Nodes searched", "Eval hash", "NNUE eval hash", "NNUE SIMD"))


def counter(pid, config):
    """perf_event_open: user-mode hardware counter (0 cycles, 1 instructions) on pid and its threads, from exec on."""
    flags = 1 | 1 << 1 | 1 << 5 | 1 << 6 | 1 << 12  # disabled, inherit, no kernel, no hypervisor, enable_on_exec
    attr = struct.pack("IIQQQQQ", 0, 112, config, 0, 0, 3, flags).ljust(112, b"\0")
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.syscall(298, ctypes.create_string_buffer(attr, 112), pid, -1, -1, 0)
    return fd if fd >= 0 else sys.exit(f"perf_event_open: {os.strerror(ctypes.get_errno())}")


class Engine:
    def __init__(self, binary, option, path):
        # The shell waits until the counters are attached, then becomes the engine.
        self.p = subprocess.Popen(["/bin/sh", "-c", 'read x; exec "$0"', binary], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, text=True, bufsize=1, env=environment(path))
        self.fds = [counter(self.p.pid, 0), counter(self.p.pid, 1)]
        self.p.stdin.write("go\nsetoption name Hash value 16\n")
        if option:
            self.p.stdin.write("setoption name {} value {}\n".format(*option.split("=", 1)))
        self.bench(1)

    def read(self):
        out = []
        for fd in self.fds:
            value, enabled, running = struct.unpack("QQQ", os.read(fd, 24))
            if enabled != running:
                sys.exit("counters were multiplexed; run not usable")
            out.append(value)
        return out

    def bench(self, depth):
        c0, i0 = self.read()
        self.p.stdin.write(f"bench {depth}\n")
        for line in self.p.stdout:
            m = re.match(r"(\d+) nodes \d+ nps", line)
            if m:
                c1, i1 = self.read()
                return int(m.group(1)), c1 - c0, i1 - i0
        sys.exit("engine died during bench")

    def close(self):
        self.p.stdin.write("quit\n")
        self.p.stdin.close()
        self.p.wait()


def other_busy(cpu):
    """Busy ticks (10 ms) summed over all other cpus."""
    with open("/proc/stat") as fh:
        rows = [line.split() for line in fh if re.match(r"cpu\d", line)]
    return sum(sum(map(int, r[1:9])) - int(r[4]) - int(r[5]) for r in rows if r[0] != f"cpu{cpu}")


def fresh_engine(binary, option, path, tmp, i):
    """Start a new copy of `binary` (new page-cache pages), then unlink the copy."""
    copy = f"{tmp}/run{i}"
    shutil.copy(binary, copy)
    try:
        return Engine(copy, option, path)
    finally:
        os.unlink(copy)


def block(path, depth, rounds, limit, tmp, items):
    """Runs inside slot.sh; prints one JSON list of rounds {build: [nodes, cycles, instructions, other cpus busy]}."""
    cpu, give_up = min(os.sched_getaffinity(0)), time.time() + 480
    random.shuffle(items)
    engines = {n: fresh_engine(b, o, path, tmp, i) for i, (n, b, o) in enumerate(items)}
    res = []
    for _ in range(rounds):
        order, row = list(engines), {}
        random.shuffle(order)
        for n in order:
            while True:
                b0, t0 = other_busy(cpu), time.time()
                r = engines[n].bench(depth)
                busy = round((other_busy(cpu) - b0) / 100 / (time.time() - t0), 2)
                if not limit or -0.05 <= busy <= limit:  # the tick counters sometimes step backwards
                    break
                if time.time() > give_up:
                    sys.exit("no quiet moment for 8 minutes; try again later")
                time.sleep(1)
            row[n] = [*r, busy]
        res.append(row)
    for e in engines.values():
        e.close()
    print(json.dumps(res))


def yield_slots():
    """slot.sh waiters poll every 5 s, so pause between rounds when both slots look wanted."""
    n = subprocess.run(["pgrep", "-fc", r"slot(8|10)?\.sh "], capture_output=True, text=True).stdout.strip()
    if int(n or 0) >= 2:
        time.sleep(random.uniform(5, 8))


def tcrit(df):  # two-sided 95%, Cornish-Fisher expansion (good to 0.5% from df 5)
    z = 1.959964
    return z + (z**3 + z) / (4 * df) + (5 * z**5 + 16 * z**3 + 3 * z) / (96 * df**2) \
        + (3 * z**7 + 19 * z**5 + 17 * z**3 - 15 * z) / (384 * df**3)


def quiet(xs):
    return statistics.mean(sorted(xs)[:max(1, len(xs) // 2)])


def report(path, blocks, cands):
    rounds = [r for b in blocks for r in b]
    lg = {n: [[100 * math.log(r[n][1] / r[n][0]) for r in b] for b in blocks] for n in rounds[0]}
    busy = statistics.mean(v[3] for r in rounds for v in r.values())

    def change(n, pick, est):
        x = [v for i in pick for v in lg[n][i]]
        base = [v for i in pick for v in lg["main"][i] + ([] if n == "dup" else lg["dup"][i])]
        return est(x) - est(base)

    everything = range(len(blocks))
    cpn = math.exp(quiet([v for b in lg["main"] for v in b]) / 100)
    print(f"\n{path}: {len(rounds)} rounds, main {cpn:.0f} cycles/node (faster half), other cpus busy {busy:.1f}")
    print(f"{'build':<14}{'mean':>8}{'95%':>7}{'block sd':>10}{'fast':>9}{'95% interval':>18}{'instr':>9}")
    for n in ["dup"] + cands:
        boot = sorted(change(n, random.choices(everything, k=len(blocks)), quiet) for _ in range(2000))
        pair = [statistics.mean(100 * math.log(r[n][1] / (r["main"][1] if n == "dup" else math.sqrt(r["main"][1] * r["dup"][1])))
                                for r in b) for b in blocks]
        sd = statistics.stdev(pair)
        ins = 100 * statistics.mean(math.log(r[n][2] / r["main"][2]) for r in rounds)
        print(f"{n:<14}{statistics.mean(pair):>+7.2f}%{'±%.2f' % (tcrit(len(pair) - 1) * sd / math.sqrt(len(pair))):>7}{sd:>9.2f}%"
              f"{change(n, everything, quiet):>+8.2f}%{f'[{boot[49]:+.2f}, {boot[1949]:+.2f}]':>18}{ins:>+8.2f}%")


def run(a):
    builds = dict(b.split("=", 1) for b in a.builds)
    if {"main", "dup"} & set(builds):
        sys.exit("names main and dup are reserved")
    tmp = os.path.join(BASE, f"ab-{os.getpid()}")
    os.mkdir(tmp)
    data = {}
    try:
        for path in a.paths.split(","):
            f = PATHS[path][0]
            bins = {"main": f"{a.main}/{f}", "dup": f"{a.main}/{f}", **{n: f"{d.split(':')[0]}/{f}" for n, d in builds.items()}}
            sig = {n: signature(b, path) for n, b in bins.items() if n != "dup"}
            print(f"{path}: bench {sig['main'][0]}, evalhash {sig['main'][1]} / {sig['main'][2]}, path {sig['main'][3]}")
            if sig["main"][3] != path:
                sys.exit(f"main reports SIMD path {sig['main'][3]}, wanted {path}")
            for n, s in sig.items():
                if s[3] != sig["main"][3]:  # shapes differ in value; the tape checks the tree
                    sys.exit(f"REJECT {n}: {s} differs from main {sig['main']}")
            data[path] = []
            for i in range(0, a.rounds, BLOCK):
                if not a.quiet_only:
                    yield_slots()
                items = json.dumps([(n, b, builds.get(n, "").partition(":")[2]) for n, b in bins.items()])
                r = subprocess.run([a.slot or BASE + ("/quiet-slot.sh" if a.quiet_only else "/slot.sh"), sys.executable, os.path.abspath(__file__), "_block", path, str(a.depth),
                                    str(min(BLOCK, a.rounds - i)), "0.3" if a.quiet_only else "0", tmp, items], capture_output=True, text=True)
                if r.returncode:
                    sys.exit(r.stdout + r.stderr)
                data[path].append(json.loads(r.stdout))
                if len({v[0] for row in data[path][-1] for v in row.values()}) != 1:
                    sys.exit(f"REJECT: node counts differ at depth {a.depth}: {data[path][-1][0]}")
                if a.json:
                    with open(a.json, "w") as fh:
                        json.dump(data, fh)
            report(path, data[path], list(builds))
            sys.stdout.flush()
    finally:
        os.rmdir(tmp)


def build(a):
    os.makedirs(a.out, exist_ok=True)
    src = os.path.abspath(a.src)
    if subprocess.run(["git", "status", "--porcelain", "-uno"], cwd=src, capture_output=True, text=True).stdout.strip():
        print("warning: SRC has uncommitted changes", file=sys.stderr)
    for f, cpu in (("native", "native"), ("v3", "x86-64-v3")):
        env = dict(os.environ, RUSTFLAGS=f"-C target-cpu={cpu} {a.rustflags}".strip())
        subprocess.run(["nice", "-n", "19", "taskset", "-c", "4-7", os.path.expanduser("~/.cargo/bin/cargo"),
                        "build", "--release", "--quiet", "-j", "2"], cwd=src, env=env, check=True)
        shutil.copy(f"{src}/target/release/rustduck", f"{a.out}/{f}")
    sha = subprocess.run(["git", "rev-parse", "HEAD"], cwd=src, capture_output=True, text=True).stdout.strip()
    print(f"built {sha} into {a.out}/native and {a.out}/v3")


if __name__ == "__main__":
    if sys.argv[1:2] == ["_block"]:
        block(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5]), sys.argv[6], json.loads(sys.argv[7]))
        sys.exit()
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    s = p.add_subparsers(dest="mode", required=True)
    b = s.add_parser("build")
    b.add_argument("src"); b.add_argument("out"); b.add_argument("--rustflags", default="")
    r = s.add_parser("run")
    r.add_argument("--main", required=True); r.add_argument("builds", nargs="*", metavar="name=DIR")
    r.add_argument("--rounds", type=int, default=40); r.add_argument("--paths", default="avx512,avx2")
    r.add_argument("--depth", type=int, default=13); r.add_argument("--json")
    r.add_argument("--quiet-only", action="store_true"); r.add_argument("--slot")
    a = p.parse_args()
    build(a) if a.mode == "build" else run(a)
