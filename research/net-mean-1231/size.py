#!/usr/bin/env python3
"""size.py ENGINE NET2: the constant that keeps the mean size of the evaluation (`MixScale`), as in mcts-lessons-1230:
stored positions of games, no search, those within 900 by the first net."""
import random, subprocess, sys
games = [l.rstrip("\n").split(";")[4] for l in open("/home/ubuntu/ml/pos.txt")][:4250]
cmds = [f"setoption name MixFile value {sys.argv[2]}", "setoption name Mix value 50"]
for g in games:
    cmds += [f"position fen {g}", "opinion"]
out = subprocess.run([sys.argv[1]], input="\n".join(cmds + ["quit", ""]), capture_output=True, text=True).stdout
v = [tuple(int(x) for x in l.split("|")[1:]) for l in out.splitlines() if l.count("|") == 3]
size = lambda s, i: sum(abs(x[i]) for x in s) / len(s)
for name, s in (("all", v), ("within 900", [x for x in v if abs(x[0]) < 900])):
    r = sorted((lambda b: size(b, 0) / size(b, 2))(random.choices(s, k=len(s))) for _ in range(300))
    print(f"{name}: {len(s)} positions, sizes first {size(s, 0):.1f} second {size(s, 1) / 2:.1f} mean {size(s, 2):.1f}, constant {size(s, 0) / size(s, 2):.4f} [{r[7]:.4f}, {r[292]:.4f}]")
