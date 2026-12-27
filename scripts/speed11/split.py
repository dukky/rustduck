#!/usr/bin/env python3
"""split.py --secs S --env K=V,.. --json F POS BIN name=mode ... : one process; record each position's evaluations,
then replay the same search with parts bypassed, modes in random order. Cycles (or CPU ns) per node, by group of positions.
POS lines: group<TAB>fen"""
import argparse, ctypes, json, math, os, random, re, statistics as st, struct, subprocess, sys, time
p = argparse.ArgumentParser(); p.add_argument("--secs", type=float, default=600); p.add_argument("--env", default=""); p.add_argument("--nodes", type=int, default=100000); p.add_argument("--json"); p.add_argument("--count", action="store_true"); p.add_argument("--npos", type=int, default=999); p.add_argument("arg", nargs="*"); A = p.parse_args()
env = {**{k: v for k, v in os.environ.items() if not k.startswith("RUSTDUCK_")}, **dict(x.split("=") for x in A.env.split(",") if x)}
class E:
    def __init__(s, b):
        s.p = subprocess.Popen(["/bin/sh", "-c", 'read x; exec "$0"', b], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env=env)
        s.f = [s.ctr(0), s.ctr(1)]; s.w("go\nsetoption name Hash value 64"); s.new()
    def w(s, t): s.p.stdin.write(t + "\n")
    def until(s, t):
        o = []
        for l in s.p.stdout:
            o.append(l)
            if l.startswith(t): return o
        sys.exit("engine died")
    def new(s): s.w("ucinewgame\nisready"); s.until("readyok")
    def ctr(s, cfg):
        at = struct.pack("IIQQQQQ", 0, 112, cfg, 0, 0, 3, 1 | 1 << 1 | 1 << 5 | 1 << 6 | 1 << 12).ljust(112, b"\0")
        return ctypes.CDLL(None).syscall(298, ctypes.create_string_buffer(at, 112), s.p.pid, -1, -1, 0)
    def read(s):
        if s.f[0] < 0: return time.clock_gettime_ns((~s.p.pid << 3) | 2), 0
        return [struct.unpack("Q", os.read(f, 24)[:8])[0] for f in s.f]
    def go(s, fen, mode):
        s.new(); s.w(f"diag mode {mode}"); s.until("diag ok"); x = s.read(); s.w(f"position fen {fen}\ngo nodes {A.nodes}"); k = 0
        o = [re.sub(r" (time|nps) \d+", "", l) for l in s.until("bestmove")]; y = s.read()
        for l in o:
            m = re.search(r" nodes (\d+)", l); k = max(k, int(m[1])) if m else k
        return [(y[0] - x[0]) / k, (y[1] - x[1]) / k], "".join(o), k
POS = [l.split("\t") for l in open(A.arg[0]).read().split("\n") if l][:A.npos]; modes = {a.split("=")[0]: int(a.split("=")[1]) for a in A.arg[2:]}; e = E(A.arg[1])
if A.count:
    tot = {}
    for g, f in POS:
        r = e.go(f, 4096); e.w("diag counts"); u = e.until("diag ok"); c = [int(x) for x in u[0].split()[1:] + u[1].split()[1:]]
        for G in (g, "all"): t = tot.setdefault(G, [0] * 105); t[104] += r[2]; [t.__setitem__(i, t[i] + v) for i, v in enumerate(c)]
    json.dump(tot, open(A.json, "w")); sys.exit()
rows = []; T0 = time.time(); base = list(modes)[0]
while time.time() < T0 + A.secs:
    for i in random.sample(range(len(POS)), len(POS)):
        g, f = POS[i]; _, ref, _ = e.go(f, 1); o = list(modes); random.shuffle(o); r = {}
        for n in o:
            c, out, _ = e.go(f, 2 | modes[n]); r[n] = c
            if out != ref: sys.exit(f"replay differs {n} {f}")
        rows.append([g, i, r])
        if time.time() > T0 + A.secs: break
json.dump(rows, open(A.json, "w"))
def t95(n): return 1.96 + 2.5 / max(1, n - 1)
print(A.env or "default", len(rows), "position runs", "cycles" if e.f[0] >= 0 else "CPU ns")
for G in ["all"] + sorted({r[0] for r in rows}):
    R = [r[2] for r in rows if G in ("all", r[0])]
    print(f"{G}: base {st.mean(x[base][0] for x in R):.0f} per node, {st.mean(x[base][1] for x in R):.0f} instr")
    for n in modes:
        v = [100 * (1 - x[n][0] / x[base][0]) for x in R]; i = [100 * (1 - x[n][1] / x[base][1]) if x[base][1] else 0 for x in R]
        s = sorted(v); k = len(s) // 5; tr = st.mean(s[k:len(s) - k])
        print(f"  {n:10s} removed {tr:+6.2f}% (mean {st.mean(v):+.2f} +-{t95(len(v)) * st.stdev(v) / math.sqrt(len(v)):.2f})  instr {st.mean(i):+.2f}%")
