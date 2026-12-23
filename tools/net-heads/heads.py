#!/usr/bin/env python3
"""Night run for cheaper final layers: 1/10-scale arms against ctl-s1 and ctl-s2, only the layer shape changed.

  heads.py pin   PIN          write a pin (inputs, sizes, times, SHA-256s) for review; starts nothing
  heads.py smoke PIN SHAPE [gpu]   8 batches of each stage on the CPU trainer, with gpu also on the GPU and compared
  heads.py run   PIN SHA      wait for START and a free GPU, then every stage in order; run it again to continue

Every shape needs its own warm start, as the control's (block2/Hm1.bin) holds 32-wide layers: the two stages of
block2.sh (6 Dec) are repeated with its 122 sources and flags, then the control's own recipe follows.
A stage that did not finish starts again from its beginning: the trainer's resume changes the sample stream.
One line per arm goes to summary.txt. Nothing here plays games: they decide, see RULES.md.
"""
import datetime, fcntl, hashlib, json, os, re, subprocess, sys, time
from pathlib import Path

HOME = Path.home(); A = HOME / "agent-runs"; D = HOME / "rustduck-data"; W = A / "net-heads"; R = W / "run"
START, LAST = "2026-12-23T18:00", "2026-12-24T05:00"  # UTC: nothing starts before START, no stage after LAST
FREE_KIB = 22 * 1024 * 1024
MANIFEST = A / "gpu1221/mix-files.txt"  # the control's 116 sources, in its order
VAL = {"g13": D / "val-g13.bin", "g19": D / "val-g19.bin", "t80mar": D / "t80/val-t80-mar.bin"}
CTL = {1: ("0.019353", "0.023776"), 2: ("0.019370", "0.023795")}  # val-g19, val-t80-mar of ctl-s1, ctl-s2
SHAPES = {  # trainer folder, --head, first layer width
    "h16": (W / "bin16", "pairwise", 16),
    "skip": (A / "ne-kbband/bin", "pairwise-skip", 32),
    "ctl": (A / "ne-kbband/bin", "pairwise", 32),  # only for the check of the source list
}
# Epoch 1 of the control's warm start (gpu-jobs/block2/Hplain.log, 6 Dec): train, val, quantized val. The trainer is
# deterministic, so the same files, order, seed and schedule must give these digits again.
KNOWN = (0.026889, 0.021328, 0.021355)
BASE = ["--hidden", "1536", "--buckets", "8", "--threads", "2", "--stream-stride", "4", "--loader-threads", "0"]
CHAIN = BASE + ["--epoch-size", "400000000", "--seed", "1"]
STAGES = {
    "plain": CHAIN + ["--epochs", "10", "--lr", "1e-3", "--lr-end", "1e-5"],
    "m1": CHAIN + ["--king-buckets", "m1", "--epochs", "1", "--lr", "2e-4", "--lr-end", "1e-5", "--keep-best"],
    "arm": BASE + ["--epochs", "4", "--epoch-size", "1707750000", "--batch", "16384", "--king-buckets", "kb16m-s4",
                   "--factorise", "--lr", "2e-4", "--lr-end", "1e-6", "--wdl-skip", "4", "--lambda", "0.5"],
}
LOCKS = []  # open lock files, inherited by the trainers: the GPU stays taken if this script dies
ORDER = [("ctl", "check", 0), ("h16", "smoke", 0), ("skip", "smoke", 0), ("h16", "plain", 1), ("h16", "m1", 1), ("h16", "arm", 1), ("h16", "arm", 2),
         ("skip", "plain", 1), ("skip", "m1", 1), ("skip", "arm", 1)]
PIN_CPUS = ["nice", "-n", "19", "ionice", "-c", "3", "taskset", "-c", "4-7"]


def say(text, name="heads.log"):
    line = f"{datetime.datetime.now(datetime.timezone.utc):%FT%TZ} {text}"
    print(line, flush=True)
    with open(W / name, "a") as f:
        f.write(line + "\n")


def need(ok, text):
    if not ok:
        raise SystemExit(f"STOP: {text}")


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while b := f.read(1 << 22):
            h.update(b)
    return h.hexdigest()


def chain_sources():
    """The file rule of block2.sh, without D2080-D2084, which were made after it ran: 122 files."""
    def names(d, *globs):
        fs = [p for g in globs for p in (D / d).glob(g)]
        return sorted(fs, key=lambda p: [int(x) if x.isdigit() else x for x in re.split(r"(\d+)", p.name)])
    skip = re.compile(r"D200[01]\.rfp|D2045|D2070|L1017|D208[0-4]")
    local = [p for p in names("local", "D20*.rfp", "L10*.rfp") if not skip.search(p.name)]
    return [D / "pool8.bin"] + names("ci9", "*.rfp") + local + names("t80", *(f"t80-2024-0{m}-*.rfp" for m in "12456"))


def stat(path):
    s = os.stat(path)
    need(s.st_size > 0 and os.access(path, os.R_OK), f"unreadable or empty: {path}")
    return [str(path), s.st_size, s.st_mtime_ns]


def snapshot():
    arm = [Path(x) for x in MANIFEST.read_text().splitlines()]
    chain = chain_sources()
    need(len(arm) == 116 and len(chain) == 122, f"{len(arm)} and {len(chain)} sources, not 116 and 122")
    held = {os.stat(v).st_ino for v in VAL.values()} | {os.stat(D / "val-current.bin").st_ino}
    for p in arm + chain:
        need(os.stat(p).st_ino not in held and not re.search(r"val|leafset|mar\b", p.name), f"held-out data in the sources: {p}")
        need(not str(p.resolve()).startswith("/mnt/"), f"source not on the main disk: {p}")
    bins = {str(SHAPES[s][0] / b) for s, *_ in ORDER for b in ("nnue-trainer", "nnue-trainer-cuda")}
    fixed = {str(p): sha(p) for p in [*bins, *VAL.values(), MANIFEST, Path(__file__).resolve()]}
    return {"order": [list(x) for x in ORDER], "stages": STAGES, "start": START, "last": LAST,
            "sha256": dict(sorted(fixed.items())), "arm": [stat(p) for p in arm], "chain": [stat(p) for p in chain]}


def command(pin, shape, stage, seed, out, gpu=True, extra=()):
    folder, head, _ = SHAPES[shape]
    files = [x for p, *_ in pin["arm" if stage == "arm" else "chain"] for x in ("--data", p)]
    cmd = [str(folder / ("nnue-trainer-cuda" if gpu else "nnue-trainer")), "train", *files, *STAGES[stage], "--head", head, "--half",
           "--shuffle-buffer", "67108864", "--val", str(VAL["g13"])]
    if stage == "arm":
        cmd += ["--seed", str(seed)]
    init = {"m1": f"{shape}-plain", "arm": f"{shape}-m1"}.get(stage)
    if init:
        cmd += ["--init", str(R / init / "net.bin")]
    return cmd + ["--out", str(out), "--checkpoint", "/dev/null", *extra]


def net_bytes(shape, kb):
    h1, h2, h = SHAPES[shape][2], 32, 1536
    return 2 * (kb * 768 * h + h + 8 * (2 * h + 1) + 8 * (h1 * h + h1 + h2 * h1 + h2 + h2 + 1))


def environment():
    bad = [k for k in os.environ if k.startswith("NNUE_")]
    need(not bad, f"unset {bad}")
    return dict(os.environ, NNUE_CUDA_HEAD_CH="1024", LD_LIBRARY_PATH=f"{HOME}/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib")


def gpu_state():
    r = subprocess.run(["/usr/lib/wsl/lib/nvidia-smi", "--query-gpu=power.limit,utilization.gpu,memory.used", "--format=csv,noheader,nounits"],
                       capture_output=True, text=True, timeout=60)
    need(r.returncode == 0, "nvidia-smi failed: " + r.stdout[-200:])
    return [float(x) for x in r.stdout.strip().split(",")]


def disk_ok():
    s = os.statvfs("/")
    need(s.f_bavail * s.f_frsize // 1024 >= FREE_KIB, "less than 22 GB free on /")


def losses(shape, kb, net):
    folder, head, _ = SHAPES[shape]
    out = {}
    for k in ("g19", "t80mar"):
        r = subprocess.run([*PIN_CPUS, str(folder / "nnue-trainer-cuda"), "eval", "--net", str(net), "--val", str(VAL[k]), "--buckets", "8",
                            "--king-buckets", kb, "--threads", "2", "--head", head], capture_output=True, text=True, env=environment())
        m = re.findall(r"loss ([0-9.]+)", r.stdout)
        need(r.returncode == 0 and len(m) == 1, f"eval of {net} failed: {(r.stdout + r.stderr)[-300:]}")
        out[k] = m[0]
    return out


def stage_run(pin, shape, stage, seed):
    name = f"{shape}-{stage}" + (f"-s{seed}" if stage == "arm" else "")
    d = R / name
    done = d / "done.json"
    if done.exists():
        need(sha(d / "net.bin") == json.loads(done.read_text())["sha256"], f"{name}: net changed since it was finished")
        return
    disk_ok()
    if d.exists():  # an attempt that did not finish: keep its log only
        n = len(list(R.glob(f"{name}.failed-*")))
        (d / "train.log").exists() and os.replace(d / "train.log", R / f"{name}.failed-{n}.log")
        for f in d.iterdir():
            f.unlink()
    d.mkdir(parents=True, exist_ok=True)
    say(f"{name}: start")
    t = time.time()
    with open(d / "train.log", "wb") as log:
        rc = subprocess.run([*PIN_CPUS, *command(pin, shape, stage, seed, d / "net.bin")], stdin=subprocess.DEVNULL, stdout=log,
                            stderr=subprocess.STDOUT, env=environment(), cwd=d, pass_fds=LOCKS).returncode
    text = (d / "train.log").read_text(errors="replace")
    epochs = re.findall(r"^epoch (\d+) .* val (\S+) \(quantized (\S+)\)", text, re.M)
    need(rc == 0 and len(epochs) == int(STAGES[stage][STAGES[stage].index("--epochs") + 1]) and "kernels cuda" in text,
         f"{name}: trainer exit {rc}, {len(epochs)} epochs, see {d}/train.log")
    kb = {"plain": 1, "m1": 1, "arm": 64}[stage]
    size = (d / "net.bin").stat().st_size
    need(size == net_bytes(shape, kb), f"{name}: net has {size} bytes, expected {net_bytes(shape, kb)}")
    for f in d.glob("net.e*.bin"):
        f.unlink()
    rec = {"sha256": sha(d / "net.bin"), "hours": round((time.time() - t) / 3600, 2), "val_g13_quantized": epochs[-1][2]}
    if stage == "arm":
        rec |= losses(shape, "kb16m-s4", d / "net.bin")
        c = CTL[seed]
        rec["line"] = (f"{shape} seed {seed}: val-g19 {rec['g19']} ({float(rec['g19']) - float(c[0]):+.6f} against ctl-s{seed}), T80 March "
                       f"{rec['t80mar']} ({float(rec['t80mar']) - float(c[1]):+.6f}), {rec['hours']} h, sha256 {rec['sha256'][:16]}, {d}/net.bin. Games decide.")
    tmp = d / "done.tmp"
    tmp.write_text(json.dumps(rec, indent=1))
    os.replace(tmp, done)
    say(f"{name}: done in {rec['hours']} h, val-g13 {rec['val_g13_quantized']}")
    if stage == "arm":
        say(rec["line"], "summary.txt")


def check(pin):
    """Six minutes: the first of the control's ten warm-start epochs once more, to show that the rebuilt list of 122 files is right."""
    if (W / "check.txt").exists():
        return
    d = R / "check"
    d.mkdir(exist_ok=True)
    env = environment()
    del env["NNUE_CUDA_HEAD_CH"]  # block2.sh had the default
    cmd = command(pin, "ctl", "plain", 1, d / "net.bin", True, ["--max-batches", "24415"])  # 400M positions, then the epoch's line
    r = subprocess.run([*PIN_CPUS, *cmd], stdin=subprocess.DEVNULL, capture_output=True, text=True, env=env, cwd=d, pass_fds=LOCKS)
    (R / "check.log").write_text(r.stdout + r.stderr)
    for f in d.iterdir():
        f.unlink()
    m = re.search(r"^epoch 1 .* train (\S+) val (\S+) \(quantized (\S+)\)", r.stdout, re.M)
    need(r.returncode == 0 and m, f"check: trainer exit {r.returncode}, see run/check.log")
    gap = max(abs(float(x) - y) for x, y in zip(m.groups(), KNOWN))
    say(f"control's warm start, epoch 1: {m.groups()}, on 6 Dec {KNOWN}: " + ("the same" if gap < 1.5e-6 else f"NOT THE SAME, by up to {gap:.6f}"), "summary.txt")
    need(gap <= 3e-4, "the control's warm start does not come out again: other data or another trainer")
    (W / "check.txt").write_text(str(gap))


def run(pin_file, want):
    os.umask(0o077)
    raw = Path(pin_file).read_bytes()
    need(hashlib.sha256(raw).hexdigest() == want, "the pin is not the reviewed one")
    pin = json.loads(raw)
    R.mkdir(parents=True, exist_ok=True)
    me = open(W / "heads.lock", "a")
    try:
        fcntl.flock(me, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        raise SystemExit("already running")
    need(snapshot() == pin, "inputs, trainers or this script changed since the pin")
    environment(), disk_ok(), gpu_state()
    now = lambda: f"{datetime.datetime.now(datetime.timezone.utc):%FT%H:%M}"
    say(f"armed, waiting for {START} UTC and the GPU")
    while now() < START:
        time.sleep(30)
    lock = open(A / "nets-gpu.lock", "a")
    fcntl.flock(lock, fcntl.LOCK_EX)  # every GPU job on this machine takes it
    LOCKS.append(lock.fileno())
    idle = 0
    while idle < 3:  # and nothing without the lock either
        watts, busy, mib = gpu_state()
        idle = idle + 1 if busy < 15 and mib < 1500 else 0
        need(now() < LAST, "the GPU did not get free")
        time.sleep(20)
    need(watts == 150, f"power limit is {watts} W, not 150")
    bad = set()
    for shape, stage, seed in ORDER:
        need(now() < LAST, "past the last start time")
        if shape in bad:
            continue
        try:
            if stage == "check":
                check(pin)
            elif stage != "smoke":
                stage_run(pin, shape, stage, seed)
            elif not (R / f"{shape}-m1/done.json").exists():
                smoke(pin, shape, True)
        except (SystemExit, OSError, subprocess.SubprocessError, ValueError, AttributeError) as e:
            bad.add(shape)  # the other shape can still run
            say(f"{shape} FAILED at {stage} seed {seed}: {e}", "summary.txt")
            need(stage != "check", "nothing trained: the warm starts would not be comparable")
    say(f"ALL DONE, failed: {sorted(bad) or 'none'}")


def smoke(pin, shape, gpu):
    """8 batches of every stage, each from the CPU trainer's net of the stage before. CPU and GPU must agree."""
    d = W / "smoke"
    d.mkdir(exist_ok=True)
    val = d / "val.bin"
    with open(VAL["g13"], "rb") as f:
        val.write_bytes(f.read(32 * 65536))
    before = None
    for stage in ("plain", "m1", "arm"):
        got = {}
        for kind in ("cpu", "gpu")[: 1 + gpu]:
            out = d / f"{shape}-{stage}-{kind}.bin"
            cmd = command(pin, shape, stage, 1, out, kind == "gpu", ["--max-batches", "8"])
            for flag, v in (("--val", val), ("--shuffle-buffer", 1048576), ("--init", before)):
                if flag in cmd:
                    cmd[cmd.index(flag) + 1] = str(v)
            r = subprocess.run([*(PIN_CPUS if gpu else []), *cmd], stdin=subprocess.DEVNULL, capture_output=True, text=True, env=environment(), cwd=d)
            text = r.stdout + r.stderr
            (d / f"{shape}-{stage}-{kind}.log").write_text(text)
            need(r.returncode == 0 and out.stat().st_size == net_bytes(shape, 64 if stage == "arm" else 1), f"smoke {shape} {stage} {kind}: {text[-300:]}")
            need("batch=16384" in text and ("kernels cuda" in text) == (kind == "gpu"), f"smoke {shape} {stage} {kind}: wrong batch or backend")
            m = re.search(r"^start val loss (\S+) \(quantized (\S+)\)", text, re.M).groups()
            m += re.search(r"^epoch 1 .* train (\S+) val (\S+) \(quantized (\S+)\)", text, re.M).groups()
            got[kind] = [float(x) for x in m]
        if gpu:
            for a, b, limit in zip(got["cpu"], got["gpu"], (2e-5, 2e-5, 5e-4, 5e-4, 5e-4)):  # 8 batches move the loss by 1e-3 to 2e-2
                need(abs(a - b) <= limit, f"smoke {shape} {stage}: CPU {got['cpu']}, GPU {got['gpu']}")
        say(f"smoke {shape} {stage}: {got}")
        before = d / f"{shape}-{stage}-cpu.bin"
    if gpu:
        for f in d.glob(f"{shape}-*.bin"):
            f.unlink()


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["pin"] and len(a) == 2:
        Path(a[1]).write_text(json.dumps(snapshot(), indent=1) + "\n")
        print(sha(a[1]))
    elif a[:1] == ["smoke"] and len(a) in (3, 4):
        smoke(json.loads(Path(a[1]).read_text()), a[2], a[3:] == ["gpu"])
    elif a[:1] == ["run"] and len(a) == 3:
        try:
            run(a[1], a[2])
        except (SystemExit, OSError, subprocess.SubprocessError, ValueError) as e:
            say(f"FAILED: {e}")
            sys.exit(1)
    else:
        sys.exit(__doc__)
