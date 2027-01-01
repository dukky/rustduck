"""The real rule (prior table, ExAcc 0) against the blanket late reductions of 18 December: overlap.py LOG... (logs with the two last columns)"""
import re, sys, numpy as np
from rows import COLS
K = COLS[:39] + ["n4", "n8"]; rows, nodes = [], 0; off = 0
for f in sys.argv[1:]:
    off += 10**12; go = 0
    for l in open(f):
        if l[0] == "P": t = l.split(); rows.append([int(x) for x in t[1:]] + [off])
        elif l[0] == "X": off += 10**12
        elif l[0] == "G": nodes += int(l.split()[2])
r = np.array(rows, dtype=np.int64); C = {c: r[:, i] for i, c in enumerate(K)}; off = r[:, -1]
assert r.shape[1] == len(K) + 1
P = np.array([int(x) for x in re.search(r"= \[(.*)\];", open(sys.path[0] + "/../../src/excl_prior.rs").read(), re.S)[1].replace("\n", " ").split(",") if x.strip()])
EDGE = [-400, -300, -200, -140, -100, -60, -30, 0, 30, 60, 100, 150, 250]
t = np.where(C["tb"] == 0, 0, np.where(C["tb"] == 3, 2, 1))
lo = P[(((np.clip(C["depth"], 3, 11) - 3) * 2 + C["cut"]) * 3 + t) * 14 + np.searchsorted(EDGE, C["se"], side="left")]
base = off + C["go"] * 10**7 + C["start"]; end = base + C["rest"]
def union(s, e):
    k = e > s; s, e = s[k], e[k]; o = np.lexsort((-e, s)); s, e = s[o], e[o]
    if not len(s): return 0
    p = np.maximum.accumulate(np.concatenate([[0], e[:-1]])); return int(np.maximum(0, e - np.maximum(s, p)).sum())
D = C["depth"] >= 3; deep = (C["cut"] == 0) & (C["depth"] >= 6); win = C["widx"] >= 0
print("nodes", nodes, "parents 3+", D.sum())
for cut in (200, 300, 400):
    s = D & (lo < -cut); u = union(base[s], end[s]); out = f"cutoff {cut}: skips {100*s[D].mean():.0f}% of parents, {100*u/nodes:.1f}% of nodes, loses {100*(s&win).sum()/(D&win).sum():.1f}% of live winners (at depth 6+ {100*(s&win&(C['depth']>5)).sum()/(win&(C['depth']>5)).sum():.1f}%)"
    for nm, n in (("from move 8", "n8"), ("from move 4", "n4")):
        k = deep & (C[n] > 0); b0, b1 = base[k] + C[n][k], end[k]
        b = union(b0, b1); both = u + b - union(np.concatenate([base[s], b0]), np.concatenate([end[s], b1]))
        out += f" | blanket {nm} touches {100*b/nodes:.1f}% of nodes, {100*both/u:.0f}% of the rule's skipped nodes"
    d = s & ~deep; out += f" | rule at parents the blanket never touched, alone {100*union(base[d], end[d])/nodes:.1f}%"
    print(out)
