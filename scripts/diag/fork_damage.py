"""Root damage of policies: fork_damage.py COST_PREFIXES EVENT_PREFIXES dev|held|all

Costs per sample come from the first run; damage per eligible move from the event run
(min(|root score change|, CAP) for each arm that lost or won a confirmed reply).
"""
import sys
import numpy as np
from fork_analyse import load

CAP = 50
c, _, _ = load(sys.argv[1])
e, imp, _ = load(sys.argv[2])
part = sys.argv[3]
eligible = {}


def inpart(g):
    return np.ones(len(g), bool) if part == "all" else (g % 3 == 0) == (part == "held")


def damage():
    """Per event-run sample: signed damage (won - lost) of arms -1, +1, +2 against as is, clamped arms repeat."""
    out = {a: np.zeros(len(e["g"])) for a in ("m1", "p1", "p2")}
    noise = []
    for i, sid in enumerate(zip(e["g"], e["sid"])):
        r = {int(f[0]): int(f[2]) for k, f in imp.get(sid, []) if k == "R"}
        if 2 not in r:
            continue
        d = lambda a: min(abs(r[a] - r[2]), CAP) if a in r else 0
        if not e["true"][i]:
            noise += [d(a) for a in (1, 3) if a in r]
            continue
        for nm, a in (("m1", 1), ("p1", 3), ("p2", 4)):
            ch = int(e["hi_" + nm][i]) - int(e["hi_z"][i])
            if ch:
                out[nm][i] = ch * d(a if a in r else 3)
    return out, noise


dmg, noise = damage()
Pc, Pe = inpart(c["g"]), inpart(e["g"])
gc, ge = np.unique(c["g"][Pc]), np.unique(e["g"][Pe])
print(part, "cost games", len(gc), "samples", Pc.sum(), "| event games", len(ge), "samples", Pe.sum(),
      "confirmed", (Pe & e["true"]).sum(), "| control arms", len(noise), "mean change", round(float(np.mean(noise or [0])), 2))
rng = np.random.default_rng(1)
Bc, Be = rng.choice(gc, (1000, len(gc))), rng.choice(ge, (1000, len(ge)))
# Both runs sample each game at a fixed rate, 5000 and 20000 per million.
RC, RE = 5000e-6, 20000e-6


def per_game(x, g, rate):
    return np.bincount(g, x, 20000) / rate


def policy(name, f, arm, ref=None):
    sc, se = f(c) & Pc, f(e) & Pe
    N = per_game(c["w"] * sc * (c["n_" + arm] - c["n_z"]), c["g"], RC)
    base = per_game(c["w"] * Pc * c["n_z"], c["g"], RC)
    D = per_game(e["w"] * se * dmg[arm], e["g"], RE)
    L = per_game(e["w"] * se * e["true"] * (e["hi_" + arm].astype(float) - e["hi_z"]), e["g"], RE)
    n, bn = N.sum() / len(gc), N[Bc].mean(1)
    d, bd = D.sum() / len(ge), D[Be].mean(1)
    l, bl = L.sum() / len(ge), L[Be].mean(1)
    p, bp = d / n * 1e6, bd / bn * 1e6
    ev = (se & e["true"] & (e["hi_" + arm] != e["hi_z"])).sum()
    s = "%-32s events %4d nodes %+6.1f%%  replies/Mn %5.0f  damage/Mn %6.0f [%.0f, %.0f]" % (
        name, ev, n / (base.sum() / len(gc)) * 100, l / n * 1e6, p, *np.nanpercentile(bp, [2.5, 97.5]))
    if ref is not None:
        s += "  vs uniform %.2f [%.2f, %.2f]" % (p / ref[0], *np.nanpercentile(bp / ref[1], [2.5, 97.5]))
    print(s)
    return p, bp


alln = lambda x: (x["width"] == 1) & (x["cut"] == 0)
cut = lambda x: (x["width"] == 1) & (x["cut"] == 1)
T = lambda x: np.ones(len(x["g"]), bool)
gap = lambda x: np.where(x["check"] == 1, 9999, x["ce"] - x["alpha"])
if __name__ == "__main__":
    up = policy("uniform +1", T, "p1")
    policy("uniform +2", T, "p2", up)
    policy("REJECTED late-8 (+2)", lambda x: alln(x) & (x["depth"] >= 6) & (x["idx"] >= 8), "p2", up)
    policy("REJECTED late-4 (+2)", lambda x: alln(x) & (x["depth"] >= 6) & (x["idx"] >= 4), "p2", up)
    policy("REJECTED cut-fail (+1)", lambda x: cut(x) & (x["idx"] >= 4) & (x["best"] < x["alpha"] - 150), "p1", up)
    policy("undo ACCEPTED check (+1)", lambda x: x["check"] == 1, "p1", up)
    policy("undo ACCEPTED child-eval (+1)", lambda x: (x["check"] == 0) & (gap(x) > -13), "p1", up)
    dn = policy("uniform -1", T, "m1")
    policy("undo ACCEPTED cut-node (-1)", cut, "m1", dn)
    if len(sys.argv) > 4:
        cells = dict(all=alln, cut=cut, pv=lambda x: x["width"] > 1)
        for a, b in ((4, 5), (6, 7), (8, 9), (10, 11), (12, 14)):
            cells[f"depth {a}-{b}"] = lambda x, a=a, b=b: (x["depth"] >= a) & (x["depth"] <= b)
        for a, b in ((3, 5), (6, 10), (11, 18), (19, 250)):
            cells[f"rank {a}-{b}"] = lambda x, a=a, b=b: (x["idx"] >= a) & (x["idx"] <= b)
        for a, b in ((-99999, -300), (-300, -150), (-150, -75), (-75, -30), (-30, 30), (30, 9000), (9000, 99999)):
            cells[f"childeval-alpha {a}..{b}"] = lambda x, a=a, b=b: (gap(x) > a) & (gap(x) <= b)
        for nm, k, v in (("child TT none", "cb", 0), ("child TT upper", "cb", 3), ("child TT lower", "cb", 2), ("improving", "improving", 1),
                         ("escape", "escape", 1), ("ttpv", "ttpv", 1), ("tt move", "ttm", 1), ("no tt move", "ttm", 0), ("exempt", "exempt", 1)):
            cells[nm] = lambda x, k=k, v=v: x[k] == v
        for r in range(7):
            cells[f"red {r}"] = lambda x, r=r: x["red"] == r
        for nm, f in cells.items():
            policy(nm + " +1", f, "p1", up)
            policy(nm + " -1", f, "m1", dn)
