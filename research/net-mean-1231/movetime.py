#!/usr/bin/env python3
"""movetime.py: processor and wall time of 25,000 nodes a move, both engines in turn on the same positions of games."""
import subprocess, sys, time
games = [l.rstrip("\n").split(";")[4] for l in open("/home/ubuntu/ml/pos.txt")][:4250][::21]
S = {"main": ["bin/main"], "mean": ["bin/mean", "setoption name MixFile value nets/rel512c.bin", "setoption name Mix value 50", "setoption name MixScale value 1018"]}
P, T = {}, {k: 0.0 for k in S}
def cpu(p):
    f = open(f"/proc/{p.pid}/stat").read().rsplit(")", 1)[1].split()
    return (int(f[11]) + int(f[12])) / 100
def ask(p, lines, end):
    p.stdin.write("\n".join(lines) + "\n"); p.stdin.flush()
    while not (l := p.stdout.readline()).startswith(end):
        if not l: sys.exit("engine died")
for k, (cmd, *opts) in S.items():
    P[k] = subprocess.Popen([cmd], stdin=-1, stdout=-1, text=True)
    ask(P[k], opts + ["setoption name Hash value 16", "isready"], "readyok")
start = {k: cpu(P[k]) for k in S}
for g in games:
    for k in S:
        ask(P[k], [f"position fen {g}", "isready"], "readyok"); t = time.time()
        ask(P[k], ["go nodes 25000"], "bestmove"); T[k] += time.time() - t
for k in S:
    print(k, f"{len(games)} moves, processor {1000 * (cpu(P[k]) - start[k]) / len(games):.0f} ms a move, wall {1000 * T[k] / len(games):.0f} ms"); P[k].kill()
