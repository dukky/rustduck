#!/usr/bin/env python3
"""pairs.py [--blocks B] [--per 12] [--nodes 30000] [--cpus 0,1,2,3] [--env K=V,..] --json F POS BEFORE AFTER
pairs.py --report F...      results of several files together
pairs.py --selftest          the estimate on made-up one-sided noise with no difference must be 0

Cost per node of AFTER against BEFORE, two builds that play identically. Four engines: two byte-identical
copies of each build. All search each position back to back in random order (outputs must agree); a block is a
fresh start of all four. Cycles (user) where counters work, else CPU time.

Estimate, per block: log cost ratio per position for each of the four (after copy, before copy) pairs, 20% trimmed
mean for each pair, then the mean of the four. Interval: t over blocks. Each pair compares one run with one run,
so one-sided noise (another job only ever adds cycles) cancels. Do NOT compare one run with the average of two and
then trim or take a median: a byte-identical binary scored -1.07% [-1.90, -0.28] that way (gab.py, 24 Dec 2026).
null: the same estimate between the two copies of one build, both builds pooled. It must contain 0.
total: log ratio of the summed cost, untrimmed; unbiased as well but noisier."""
import argparse, ctypes, json, math, os, random, re, shutil, statistics as st, struct, subprocess, sys, tempfile, threading, time
ARMS = ("b1", "b2", "a1", "a2")
def trim(v):
    v = sorted(v); k = len(v) // 5
    return st.mean(v[k:len(v) - k])
def t95(df):
    z = 1.959964
    return z + (z**3 + z) / (4 * df) + (5 * z**5 + 16 * z**3 + 3 * z) / (96 * df**2) + (3 * z**7 + 19 * z**5 + 17 * z**3 - 15 * z) / (384 * df**3)
def ci(x): return f"{st.mean(x):+.2f} +-{t95(len(x) - 1) * st.stdev(x) / math.sqrt(len(x)):.2f}%"
def pair(rows, x, y, k=0): return trim([100 * math.log(r[x][k] / r[y][k]) for r in rows])
def estimate(rows, k=0): return st.mean(pair(rows, a, b, k) for a in ("a1", "a2") for b in ("b1", "b2"))
def total(rows): return 100 * math.log(sum(r["a1"][0] + r["a2"][0] for r in rows) / sum(r["b1"][0] + r["b2"][0] for r in rows))
def selftest():
    random.seed(1); new, old = [], []
    for _ in range(4000):
        rows = [{n: [math.exp(random.gauss(0, .01) + (random.expovariate(16) if random.random() < .3 else 0))] for n in ARMS} for _ in range(12)]
        new.append(estimate(rows))
        old.append(trim([100 * (math.log(r["a1"][0]) - (math.log(r["b1"][0]) + math.log(r["b2"][0])) / 2) for r in rows]))
    print("no difference: this tool", ci(new), "  one run against the average of two", ci(old))
    sys.exit(0 if abs(st.mean(new)) < 0.05 and st.mean(old) < -0.2 else "selftest FAILED")
def report(files):
    B = [b for f in files for b in json.load(open(f))["blocks"]]; J = json.load(open(files[0]))
    full = {n: max(b["huge"][m] for b in B for m in ARMS if m[0] == n) for n in "ab"}
    ok = [b["rows"] for b in B if all(b["huge"][m] >= full[m[0]] - 4 for m in ARMS)]
    print(f"{J['before']} -> {J['after']} {J['env']} cpus {J['cpus'] or 'slot'} {J['unit']}: {len(ok)} of {len(B)} blocks on full 2 MB pages (before {full['b']}, after {full['a']} MB)")
    if len(ok) < 3: return print("  too few blocks")
    n = [pair(r, "a1", "a2") for r in ok] + [pair(r, "b1", "b2") for r in ok]
    ins = f"   instr {st.mean(estimate(r, 1) for r in ok):+.2f}%" if ok[0][0]["b1"][1] else ""
    print(f"  change {ci([estimate(r) for r in ok])}   total {ci([total(r) for r in ok])}   null {ci(n)}{ins}")
class E:
    def __init__(s, b, cpu, tmp, env):
        with LOCK:
            c = tempfile.mktemp(dir=tmp); shutil.copy(b, c)
            s.p = subprocess.Popen((["taskset", "-c", cpu] if cpu else []) + ["/bin/sh", "-c", 'read x; exec "$0"', c], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=env)
        s.f = [s.ctr(0), s.ctr(1)]; s.p.stdin.write("go\nsetoption name Hash value 64\nucinewgame\nisready\n")
        for l in s.p.stdout:
            if l.startswith("readyok"): break
        os.unlink(c)
    def ctr(s, cfg):
        at = struct.pack("IIQQQQQ", 0, 112, cfg, 0, 0, 3, 1 | 1 << 1 | 1 << 5 | 1 << 6 | 1 << 12).ljust(112, b"\0")
        return ctypes.CDLL(None).syscall(298, ctypes.create_string_buffer(at, 112), s.p.pid, -1, -1, 0)
    def read(s):
        if s.f[0] < 0: return time.clock_gettime_ns((~s.p.pid << 3) | 2), 0
        return [struct.unpack("Q", os.read(f, 24)[:8])[0] for f in s.f]
    def go(s, fen, n):
        x = s.read(); s.p.stdin.write(f"position fen {fen}\ngo nodes {n}\n"); o = []; k = 0
        for l in s.p.stdout:
            m = re.search(r" nodes (\d+)", l); k = max(k, int(m[1])) if m else k
            o.append(re.sub(r" (time|nps) \d+", "", l))
            if l.startswith("bestmove"): break
        else: os._exit(5)
        y = s.read(); return [(y[0] - x[0]) / k, (y[1] - x[1]) / k], o
    def huge(s): return int(re.search(r"AnonHugePages:\s+(\d+)", open(f"/proc/{s.p.pid}/smaps_rollup").read())[1]) // 1024
    def close(s):
        s.p.stdin.write("quit\n"); s.p.stdin.close(); s.p.wait(); [os.close(f) for f in s.f if f >= 0]
def worker(cpu, tmp, env, out):
    for _ in range(A.blocks):
        if time.time() > T0 + A.max or os.path.exists("STOP"): return
        o = list(ARMS); random.shuffle(o); e = {n: E(A.arg[1] if n[0] == "b" else A.arg[2], cpu, tmp, env) for n in o}; rows = []
        for f in random.sample(P, A.per):
            random.shuffle(o); r = {n: e[n].go(f, A.nodes) for n in o}
            if any(v[1] != r["b1"][1] for v in r.values()): print("DIFFERENT PLAY", f); os._exit(3)
            rows.append({n: v[0] for n, v in r.items()})
        out.append({"huge": {n: x.huge() for n, x in e.items()}, "rows": rows}); [x.close() for x in e.values()]
if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--blocks", type=int, default=60); p.add_argument("--per", type=int, default=12); p.add_argument("--nodes", type=int, default=30000); p.add_argument("--max", type=float, default=560)
    p.add_argument("--cpus", default=""); p.add_argument("--env", default=""); p.add_argument("--json"); p.add_argument("--report", action="store_true"); p.add_argument("--selftest", action="store_true"); p.add_argument("arg", nargs="*"); A = p.parse_args()
    if A.selftest: selftest()
    if A.report: report(A.arg); sys.exit()
    T0 = time.time(); LOCK = threading.Lock(); P = [l for l in open(A.arg[0]).read().split("\n") if l]; out = []
    env = {**{k: v for k, v in os.environ.items() if not k.startswith("RUSTDUCK_")}, **dict(x.split("=") for x in A.env.split(",") if x)}
    probe = E.ctr.__get__(type("X", (), {"p": type("Y", (), {"pid": os.getpid()})})())(0)
    with tempfile.TemporaryDirectory(dir=".") as tmp:
        th = [threading.Thread(target=worker, args=(c, os.path.abspath(tmp), env, out)) for c in A.cpus.split(",")]; [t.start() for t in th]; [t.join() for t in th]
    json.dump({"before": A.arg[1], "after": A.arg[2], "env": A.env, "cpus": A.cpus, "unit": "cycles" if probe >= 0 else "CPU ns", "blocks": out}, open(A.json, "w")); report([A.json])
