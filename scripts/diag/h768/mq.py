#!/usr/bin/env python3
"""mq.py --cpu C --max SECS [--env K=V,..] --json F POS NAME=BIN NAME=BIN ...   |   mq.py --report BASE F...
Cost per node of several builds that play alike, on a machine where other jobs slow single runs by up to 40%.
Every engine plays the same sequence (ucinewgame, then POS one by one), so the work of a position is the same in
every pass and noise only adds. All engines search a position back to back in random order. Per engine and position
the cost is the mean of the cheapest quarter over the passes; a change is the mean log ratio over the positions.
Interval: jackknife over groups of passes. A byte-identical copy of the base must read 0.
BIN may carry +VAR=VALUE (environment) and +opt:Name=Value (UCI option). --free: the engines may play differently (two nets)."""
import shutil, argparse, ctypes, json, math, os, random, re, statistics as st, struct, subprocess, sys, time
p = argparse.ArgumentParser(); p.add_argument("--cpu"); p.add_argument("--max", type=float, default=300); p.add_argument("--env", default=""); p.add_argument("--nodes", type=int, default=30000)
p.add_argument("--restart", type=int, default=3); p.add_argument("--npos", type=int, default=60); p.add_argument("--json"); p.add_argument("--report"); p.add_argument("--q", type=float, default=.25); p.add_argument("--free", action="store_true"); p.add_argument("arg", nargs="*"); A = p.parse_args()
SEQ = 0
class E:
    def __init__(s, b, env):
        # a fresh copy each time: one file keeps its pages, and with them a steady placement error of up to 1%
        global SEQ; SEQ = SEQ + 1; t = f"/dev/shm/wf{os.getpid():07d}{SEQ:05d}"; shutil.copy(b.split("+")[0], t)
        s.t = t
        s.p = subprocess.Popen(["taskset", "-c", A.cpu, "/bin/sh", "-c", 'read x; exec "$0"', t], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env={**env, **dict(x.split("=") for x in b.split("+")[1:] if not x.startswith("opt:"))})
        s.f = [s.ctr(0), s.ctr(1)]; s.p.stdin.write("go\nsetoption name Hash value 64\n" + "".join("setoption name {} value {}\n".format(*x[4:].split("=")) for x in b.split("+")[1:] if x.startswith("opt:"))); s.new(); os.unlink(s.t)
    def new(s):
        s.p.stdin.write("ucinewgame\nisready\n")
        for l in s.p.stdout:
            if l.startswith("readyok"): return
        sys.exit("engine died")
    def ctr(s, cfg):
        at = struct.pack("IIQQQQQ", 0, 112, cfg, 0, 0, 3, 1 | 1 << 1 | 1 << 5 | 1 << 6 | 1 << 12).ljust(112, b"\0")
        return ctypes.CDLL(None).syscall(298, ctypes.create_string_buffer(at, 112), s.p.pid, -1, -1, 0)
    def read(s):
        if s.f[0] < 0: return time.clock_gettime_ns((~s.p.pid << 3) | 2), 0
        return [struct.unpack("Q", os.read(f, 24)[:8])[0] for f in s.f]
    def go(s, fen):
        x = s.read(); s.p.stdin.write(f"position fen {fen}\ngo nodes {A.nodes}\n"); o = []; k = 0
        for l in s.p.stdout:
            m = re.search(r" nodes (\d+)", l); k = max(k, int(m[1])) if m else k
            o.append(re.sub(r" (time|nps) \d+", "", l))
            if l.startswith("bestmove"): break
        else: sys.exit("engine died")
        y = s.read(); return [(y[0] - x[0]) / k, (y[1] - x[1]) / k], hash("".join(o))
    def close(s): s.p.stdin.write("quit\n"); s.p.stdin.close(); s.p.wait(); [os.close(f) for f in s.f if f >= 0]
def low(v): v = sorted(v); return st.mean(v[:max(1, round(len(v) * A.q))])
def report(files, base):
    D = [json.load(open(f)) for f in files]; P = [x for d in D for x in d["passes"]]; names = [n for n in D[0]["names"] if all(n in d["names"] for d in D)]
    C = {n: [[x[n][i][0] for x in P] for i in range(len(P[0][base]))] for n in names}
    def est(n, idx, b=base): return 100 * st.mean(math.log(low([a[j] for j in idx]) / low([z[j] for j in idx])) for a, z in zip(C[n], C[b]))
    G = min(20, len(P)); al = range(len(P)); t = 2.09 if G >= 18 else 2.3
    lv = [st.mean(x[base][i][0] for i in range(len(x[base]))) for x in P]
    print(f"{D[0]['env'] or '512'} cpu {D[0]['cpu']}: {len(P)} passes x {len(P[0][base])} positions, base {st.mean(low(c) for c in C[base]):.1f} (all runs {st.mean(lv):.1f})")
    for n in names:
        if n == base: continue
        jk = [est(n, [j for j in al if j % G != g]) for g in range(G)]; m = st.mean(jk)
        se = math.sqrt((G - 1) / G * sum((x - m) ** 2 for x in jk))
        i = 100 * st.mean(math.log(a[0] / b[0]) for a, b in zip(P[-1][n], P[-1][base])) if False else (100 * st.mean(math.log(a[1] / b[1]) for a, b in zip(P[-1][n], P[-1][base])) if P[0][base][0][1] else 0)
        print(f"  {n:10s} {est(n, al):+.2f} +-{t * se:.2f}%   instr {i:+.2f}%")
if A.report: report(A.arg, A.report); sys.exit()
T0 = time.time(); POS = [l for l in open(A.arg[0]).read().split("\n") if l][:A.npos]; B = dict(x.split("=", 1) for x in A.arg[1:]); names = list(B); passes = []; ref = {}
env = {**{k: v for k, v in os.environ.items() if not k.startswith("RUSTDUCK_")}, **dict(x.split("=") for x in A.env.split(",") if x)}
def save(): json.dump({"names": names, "env": A.env, "cpu": A.cpu, "passes": passes}, open(A.json, "w"))
while time.time() < T0 + A.max:
    o = names[:]; random.shuffle(o); e = {n: E(B[n], env) for n in o}
    for _ in range(A.restart):
        [x.new() for x in e.values()]; r = {n: [] for n in names}
        for i, f in enumerate(POS):
            random.shuffle(o)
            for n in o:
                c, h = e[n].go(f); r[n].append(c)
                if ref.setdefault((i, n if A.free else 0), h) != h: sys.exit(f"DIFFERENT PLAY {n} {f}")
        passes.append(r)
        if time.time() > T0 + A.max: break
    [x.close() for x in e.values()]
save(); report([A.json], names[0])
