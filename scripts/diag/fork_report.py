"""Tables from fork_probe.py rows: fork_report.py PREFIX[,PREFIX..] [dev|held|all]"""
import sys
import numpy as np
from fork_analyse import load, price

c, impact, rows = load(sys.argv[1])
part = sys.argv[2] if len(sys.argv) > 2 else "dev"
P = np.ones(len(c["g"]), bool) if part == "all" else (c["g"] % 3 == 0) == (part == "held")
al = c["alpha"]
nullw = c["width"] == 1
alln = nullw & (c["cut"] == 0)
cut = nullw & (c["cut"] == 1)
print(len(np.unique(c["g"][P])), "games", P.sum(), "samples;", "confirmed", (P & c["true"]).sum(),
      "missed by current", (P & c["true"] & ~c["hi_z"]).sum(), "and node ended low",
      (P & c["true"] & ~c["hi_z"] & c["nodelow"]).sum())


def ci(a):
    return "[%.0f, %.0f]" % tuple(np.nanpercentile(a, [2.5, 97.5]))


def line(name, sel, frm, to, ref=None, extra=None):
    sel = sel & P
    L, N, bL, bN = price(c, sel, frm, to, extra=extra)
    raw = (sel & c["true"] & (c["hi_" + frm] != c["hi_" + to])).sum()
    share = N / (c["w"] * P * c["n_z"]).sum() * 100
    p, bp = L / N * 1e6, bL / bN * 1e6
    s = "%-34s n %6d events %4d  nodes %+6.1f%%  replies per Mnode %6.0f %s" % (name, sel.sum(), raw, share, p, ci(bp))
    if ref is not None:
        rr = bp / ref
        s += "  ratio to uniform %.2f [%.2f, %.2f]" % (p / np.median(ref), *np.nanpercentile(rr, [2.5, 97.5]))
    print(s)
    return bp


T = np.ones(len(P), bool)
D = c["depth"] >= 6
for extra, nm in ((None, "ALL MISSES"), (c["nodelow"], "MISSES WHERE THE NODE ENDED LOW")):
    print("\n==", nm)
    up = line("uniform +1", T, "z", "p1", extra=extra)
    line("uniform +1, depth>=6", D, "z", "p1", up, extra)
    line("REJECTED late-8 (+2)", alln & D & (c["idx"] >= 8), "z", "p2", up, extra)
    line("REJECTED late-4 (+2)", alln & D & (c["idx"] >= 4), "z", "p2", up, extra)
    line("REJECTED cut-fail (+1)", cut & (c["idx"] >= 4) & (c["best"] < al - 150), "z", "p1", up, extra)
    line("undo ACCEPTED check term (+1)", c["check"] == 1, "z", "p1", up, extra)
    line("undo ACCEPTED child-eval term (+1)", (c["check"] == 0) & (c["ce"] > al - 13), "z", "p1", up, extra)
    dn = line("uniform -1", T, "z", "m1", extra=extra)
    line("undo ACCEPTED cut-node term (-1)", cut, "z", "m1", dn, extra)
    for k, sels in dict(
        node=[("all", alln), ("cut", cut), ("pv", ~nullw)],
        depth=[(f"{a}-{b}", (c["depth"] >= a) & (c["depth"] <= b)) for a, b in ((4, 5), (6, 7), (8, 9), (10, 14))],
        rank=[(f"{a}-{b}", (c["idx"] >= a) & (c["idx"] <= b)) for a, b in ((3, 5), (6, 10), (11, 18), (19, 99))],
        red=[(str(r), c["red"] == r) for r in range(0, 7)],
        childeval=[(f"{a}..{b}", (c["check"] == 0) & (c["ce"] - al > a) & (c["ce"] - al <= b)) for a, b in
                   ((-9999, -300), (-300, -150), (-150, -75), (-75, -30), (-30, 30), (30, 9999))],
    ).items():
        for nm2, sel in sels:
            line(f"{k} {nm2} +1", sel, "z", "p1", up, extra)
            line(f"{k} {nm2} -1", sel, "z", "m1", dn, extra)

# Root impact: first ancestors changed and final root move.
print("\n== IMPACT (forced full depth vs as is)")
idx = {(g, s): i for i, (g, s) in enumerate(zip(c["g"], c["sid"]))}
stat = {}
for sid, recs in impact.items():
    if sid not in idx or not P[idx[sid]]:
        continue
    i = idx[sid]
    ch = {0: {}, 1: {}}
    root = {}
    for k, f in recs:
        if k == "C":
            ch[int(f[0])][int(f[1])] = int(f[2])
        else:
            root[int(f[0])] = (f[3], int(f[2]))
    if len(root) < 2:
        continue
    ply = c["ply"][i]
    run = 0
    for p in range(ply, 0, -1):
        if ch[0].get(p) == ch[1].get(p):
            break
        run += 1
    kind = "event" if c["true"][i] else "control"
    for key in ((kind, "any"), (kind, "cut" if cut[i] else "all" if alln[i] else "pv")):
        stat.setdefault(key, []).append((run >= 1, run >= 2, run >= 3, run >= 4, root[0][0] != root[1][0], abs(root[0][1] - root[1][1])))
for k in sorted(stat):
    a = np.array(stat[k], float)
    print(k, len(a), "flips node/parent/2up/3up, root move changed, |score change|", np.round(a.mean(0), 3))
