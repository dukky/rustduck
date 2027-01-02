#!/usr/bin/env python3
"""The free ceiling test of docs/teacher-net-2027-01-02.md: how close are labels, nets, short searches and their blends to deep searches and to results?
an.py DATA WORK: DATA = files of rescore-net-1226 (big-*.fen, *.deep, out-*.txt, rec-all.bin, dump/), WORK = new dumps and searches. Blend: (1-w) sig(k1 stored) + w sig(k2 teacher), fitted on one half, read on the other."""
import sys, numpy as np
D, W = sys.argv[1], sys.argv[2]; SRC = "pool8 ci9 d20 g19 lc0 mar".split(); rng = np.random.default_rng(1)
sig = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
src, idx, fen, sto, res = [], [], [], [], []
for s, f in enumerate(SRC):
    for l in open(f"{D}/big-{f}.fen"): t = l.rstrip("\n").split("\t"); src.append(s); idx.append(t[0]); fen.append(t[1]); sto.append(float(t[2])); res.append(float(t[3]) / 2)
src, sto, res = np.array(src), np.array(sto), np.array(res); N = len(src); key = {(SRC[s], i): n for n, (s, i) in enumerate(zip(src, idx))}
stm = np.array([1. if " w " in f else -1. for f in fen]); fold = np.concatenate([np.arange((src == s).sum()) & 1 for s in range(6)])
skip = np.concatenate([np.arange((src == s).sum()) < 16 for s in range(6)])
X = {"stored": sto}
for n in ("main", "h1024bl", "ctl-s2", "pairs-s2", "pf-s2", "pieces-s2", "ap32h-s2"): X[n] = 400 * stm * np.fromfile(f"{W}/dump/{n}", "<f4").reshape(-1, 2)[:, 0]   # a logit, side to move
for n in ("qat3", "as1", "as2"): X["old:" + n] = stm * np.fromfile(f"{D}/dump/{n}", "<f4") * 1.   # the nets before attack inputs
def table(f, names, mul=2.):
    for n in names: X[n] = np.full(N, np.nan)
    for l in open(f):
        t = l.split()
        for n, v in zip(names, t[2:]): X[n][key[t[0], t[1]]] = mul * float(v)
table(W + "/rd.txt", ["main 300", "main 1000", "main 5000"]); table(W + "/ap.txt", ["ap 300", "ap 1000", "ap 5000"])
table(W + "/SFstatic.txt", ["SF19 pawns"], 1.); table(W + "/SFint.txt", ["SF19 static"], 1.)
P = lambda n, k=1.: sig(k * X[n] / 400)
def mean(ns):
    z = [X[n] * np.nanstd(np.clip(X["main"], -1500, 1500)) / np.nanstd(np.clip(X[n], -1500, 1500)) for n in ns]; return np.mean(z, 0)
NEW = ["main", "ctl-s2", "pairs-s2", "pf-s2", "pieces-s2", "ap32h-s2"]
X["main+ap"] = mean(["main", "ap32h-s2"]); X["mean of 6"] = mean(NEW); X["mean of 6 + 3 old"] = mean(NEW + ["old:qat3", "old:as1", "old:as2"])
for a in ("main 5000", "ap 5000"): pass
J = {j: np.full(N, np.nan) for j in "BS"}
for f in SRC:
    for l in open(f"{D}/B-{f}.deep"):
        t = l.split()
        if t[1] != "none": J["B"][key[f, t[0]]] = 2 * (np.sign(float(t[2])) * 3e4 if t[1] == "mate" else float(t[2]))
for l in open(W + "/S250.txt"):
    t = l.split(); J["S"][key[t[0], t[1]]] = 2 * float(t[2])
def newton(x, y):
    k = 1.
    for _ in range(40): p = sig(k * x); k += ((y - p) * x).sum() / (p * (1 - p) * x * x).sum()
    return k
T = {}
for j in "BS":
    T[j] = np.full(N, np.nan)
    for kind in (0, 1):   # scale of the judge: the results' slope over that of the stored label, as in the study of 26 December
        m = ((src >= 4) == kind) & np.isfinite(J[j]) & ~skip; k = newton(np.clip(J[j][m], -8000, 8000) / 400, res[m]) / newton(sto[m] / 400, res[m]); T[j][m] = sig(k * J[j][m] / 400); print(f"judge {j} kind {kind}: n {m.sum()}, scale {k:.3f}")
def fit(f, x0, steps=(.3, .1, .03, .01, .003)):
    """Coordinate search: small, smooth, 1 to 4 numbers."""
    x = np.array(x0, float); b = f(x)
    for s in steps:
        go = True
        while go:
            go = False
            for i in range(len(x)):
                for d in (s, -s):
                    y = x.copy(); y[i] += d; v = f(y)
                    if v < b - 1e-12: x, b, go = y, v, True
    return x
def cross(model, x0, m, t, loss):
    e = np.full(N, np.nan); par = []
    for h in (0, 1):
        tr, te = m & (fold != h), m & (fold == h); p = fit(lambda q: loss(model(q, tr), t[tr]).mean(), x0); par.append(p); e[te] = loss(model(p, te), t[te])
    return e, np.mean(par, 0)
sq = lambda p, t: (p - t) ** 2
def ll(p, t): p = np.clip(p, 1e-6, 1 - 1e-6); return -(t * np.log(p) + (1 - t) * np.log(1 - p))
one = lambda n: lambda q, m: sig(q[0] * X[n][m] / 400)
mix = lambda n: lambda q, m: (1 - q[0]) * sig(q[1] * sto[m] / 400) + q[0] * sig(q[2] * X[n][m] / 400)
def boot(*e, B=1000):   # ratios to the first
    n = len(e[0]); c = rng.integers(0, n, (B, n)) if n < 2e4 else None
    if c is None: w = rng.poisson(1., (200, n)); s = [w @ x for x in e]
    else: s = [x[c].sum(1) for x in e]
    return s
G = {"OWN": src < 4, "held-out own": src == 3, "LC0": src >= 4}; L = {}
C = [n for n in X if n != "stored"]
if __name__ == "__main__":
    for g, gm in G.items():
        for j in (sys.argv[3].split(",") if len(sys.argv) > 3 else ("B", "S", "result")):
            t = res if j == "result" else T[j]; loss = ll if j == "result" else sq
            m0 = gm & ~skip & np.isfinite(t) & np.isfinite(sto); cols = [n for n in C if j != "S" or not n.startswith("SF19")]
            if j == "result": cols = [n for n in cols if np.isfinite(X[n][m0]).all()]
            m = m0 & np.all([np.isfinite(X[n]) for n in cols], 0); es, _ = cross(one("stored"), [1.], m, t, loss); r0 = es[m]
            bm, _ = cross(mix("main"), [.4, 1., .6], m, t, loss); bm = bm[m]
            print(f"\n== {g}, judge {j}, n {m.sum()}: stored label {'rmse %.4f' % r0.mean() ** .5 if j != 'result' else '%.5f' % r0.mean()}\n{'teacher':20} {'alone %':>10} {'blend %':>28} {'blend less blend with main':>30}  weight, scales")
            for n in cols:
                a, _ = cross(one(n), [1.], m, t, loss); b, p = cross(mix(n), [.4, 1., .6], m, t, loss); a, b = a[m], b[m]
                s0, sb, sm = boot(r0, b, bm); q = lambda v: "%+.1f [%+.1f, %+.1f]" % v if j != "result" else "%+.2f [%+.2f, %+.2f]" % v
                x = 100 * (sb / s0 - 1); y = 100 * (sb - sm) / s0
                print(f"{n:20} {100 * (a.mean() / r0.mean() - 1):+10.1f} {q((100 * (b.mean() / r0.mean() - 1), *np.percentile(x, [2.5, 97.5]))):>28} {q((100 * (b.mean() - bm.mean()) / r0.mean(), *np.percentile(y, [2.5, 97.5]))):>30}  {np.round(p, 2)}")
