#!/usr/bin/env python3
"""check.py ENGINE NET2 NET2-as-trained [positions] [--main]: the engine's `opinion` on positions of games, against
scripts/netref.py (both nets from their descriptions) and against the mean worked out here. --main: NET2 is main's net."""
import math, subprocess, sys
sys.path.insert(0, "scripts")
import netref
eng, file, raw = sys.argv[1:4]
n = int(sys.argv[4]) if len(sys.argv) > 4 else 40
K = 288 / 2
games = [l.rstrip("\n").split(";")[4] for l in open("/home/ubuntu/ml/pos.txt")][:4250][:: max(1, 4250 // n)][:n]


def run(mix, scale):
    cmds = [f"setoption name MixFile value {file}", f"setoption name Mix value {mix}", f"setoption name MixScale value {scale}"]
    for f in games:
        cmds += [f"position fen {f}", "opinion"]
    out = subprocess.run([eng], input="\n".join(cmds + ["quit", ""]), capture_output=True, text=True).stdout
    return [[x.strip() for x in l.split("|")] for l in out.splitlines() if l.count("|") == 3]


def net(desc, files):
    return netref.Net(netref.Desc(f"net/desc/{desc}.net"), files)


one = net("h1024", "net/nnue.bin,net/rel.bin")
two = net("h1024" if "--main" in sys.argv else "rel512c", raw)
a, b = run(50, 1000), run(35, 1020)
fens = [x[0] for x in a]
assert fens == [x[0] for x in b] and len(fens) == len(games)
worst = [0, 0]
bad = 0
for f, x, y in zip(fens, a, b):
    e1, e2 = one.evaluate(f), two.evaluate(f)
    r1, r2 = e1["score"], e2["score"]
    for w, s, l in ((.5, 1., x), (.35, 1.02, y)):
        v1, v2 = int(r1 / 2), int(r2 / 2)
        p = (1 - w) / (1 + math.exp(-v1 / K)) + w / (1 + math.exp(-v2 / K))
        m = math.log(p / (1 - p)) * K * s if 1e-12 < p < 1 - 1e-12 else float("nan")
        ok = int(l[1]) == v1 and int(l[2]) == r2 and abs(int(l[3]) - m) <= .51
        bad += not ok
        if w == .5 and fens.index(f) < 12 or not ok:
            print("ok " if ok else "BAD", f, f"| netref {v1}, {r2} | engine {l[1]}, {l[2]} | mean by hand {m:.2f}, engine {l[3]}")
print(len(fens), "positions at two weights, wrong:", bad)
sys.exit(bad > 0)
