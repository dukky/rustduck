"""Read fork_probe.py rows. `load(prefix)` returns numpy columns, one row per sample."""
import json, sys
import numpy as np

S = ("ply depth idx red raw alpha width best se ce hist cont coup cut pv ttpv ttm escape check improving exempt "
     "cb cd cs cm tb td ts excl").split()


def load(prefix):
    rows = {}
    out = []
    impact = {}
    for path in prefix.split(","):
        for line in open(path + ".rows"):
            f = line.split()
            k, g = f[0], int(f[1])
            if k == "G":
                continue
            sid = (g, int(f[2]))
            if k == "S":
                v = f[4:]
                r = dict(zip(S, map(int, v[:-2])))
                r.update(g=g, a={}, t=None, n=None, mv=v[-2], key=f[3])
                rows[sid] = r
                out.append(r)
            elif k == "A":
                d, r2, s1, s, n1, n = map(int, f[3:])
                rows[sid]["a"][d] = (s1, s, n1, n)
            elif k == "T":
                rows[sid]["t"] = tuple(map(int, f[3:]))
            elif k == "N":
                rows[sid]["n"] = tuple(map(int, f[3:]))
            elif k in "CR":
                impact.setdefault(sid, []).append((k, f[3:]))
    out = [r for r in out if r["t"] and 0 in r["a"]]
    c = {k: np.array([r[k] for r in out]) for k in S + ["g"]}
    al = c["alpha"]
    c["w"] = np.where(c["depth"] < 6, 4.0, 1.0)
    for d, nm in ((-1, "m1"), (0, "z"), (1, "p1"), (2, "p2")):
        # A clamped arm repeats the nearest one that ran.
        near = {-1: (-1, 0), 0: (0,), 1: (1, 0), 2: (2, 1, 0)}[d]
        arm = [next(r["a"][x] for x in near if x in r["a"]) for r in out]
        c["hi_" + nm] = np.array([x[1] for x in arm]) > al
        c["pr_" + nm] = np.array([x[0] for x in arm]) > al
        c["n_" + nm] = np.array([x[3] for x in arm], float)
        c["np_" + nm] = np.array([x[2] for x in arm], float)
    c["s_z"] = np.array([r["a"][0][0] for r in out])
    t = np.array([r["t"] for r in out])
    c["true"] = (t[:, 0] > al) & (t[:, 1] > al)
    c["full"] = t[:, 0] > al
    c["n_full"] = t[:, 2].astype(float)
    # Node ended low although this move was a confirmed reply: the miss changed the node.
    c["nodelow"] = np.array([r["n"] is not None and r["n"][0] == 0 and r["n"][2] == 0 for r in out])
    c["sid"] = np.array([sid[1] for sid, r in rows.items() if r["t"] and 0 in r["a"]])
    return c, impact, rows


def price(c, sel, frm, to, boot=400, seed=1, extra=None):
    """Replies lost and nodes saved when moves in `sel` go from arm `frm` to arm `to`."""
    m = sel
    w = c["w"] * m
    if extra is not None:
        w = w * extra
    lost = w * (c["true"] * (c["hi_" + frm].astype(float) - c["hi_" + to]))
    saved = c["w"] * m * (c["n_" + frm] - c["n_" + to])
    G = c["g"].max() + 1
    L, N = np.bincount(c["g"], lost, G), np.bincount(c["g"], saved, G)
    ids = np.unique(c["g"])
    rng = np.random.default_rng(seed)
    b = rng.choice(ids, (boot, len(ids)))
    return L.sum(), N.sum(), L[b].sum(1), N[b].sum(1)
