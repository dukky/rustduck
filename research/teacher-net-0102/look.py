#!/usr/bin/env python3
"""One look, all moves, all replies, small searches, and the bound for a layer that sees replies. look.py DATA WORK"""
import io, contextlib, numpy as np
with contextlib.redirect_stdout(io.StringIO()): from an import *
K = 30.   # soft minimum and maximum, cp
new = ["moves", "moves+q", "replies", "replies+q"]; Z = {n: np.full(N, np.nan) for n in new}; F2 = np.full((N, 14), np.nan); cost = []
X["one look"] = np.full(N, np.nan); X["quiescence"] = np.full(N, np.nan)
for f in SRC:
    for l in open(f"{W}/tree-{f}.txt"):
        t = l.split(); i = key[f, t[0]]; s = stm[i]
        if t[3] == "0": continue
        M = np.clip(np.array([[float(x) for x in c.split(",")] for c in t[7:]]), -3000, 3000); cost.append([int(t[3]), int(t[4]), int(t[5]), int(t[6])])
        for k, n in enumerate(new): Z[n][i] = 2 * s * M[:, k].max()
        X["one look"][i], X["quiescence"][i] = 2 * s * float(t[1]), 2 * s * float(t[2])
        o = lambda v, j: np.sort(v)[::-1][min(j, len(v) - 1)]; soft = lambda v: K * np.log(np.exp((v - v.max()) / K).mean()) + v.max()
        r, q, c = M[:, 2], M[:, 3], M[:, 1]
        F2[i] = s * np.array([float(t[1]), float(t[2]), c.max(), r.max(), q.max(), o(q, 1), o(q, 2), soft(q), soft(r), soft(c), np.median(q), o(r, 1), 50 * np.log((q > q.max() - 30).sum()), 50 * np.log(len(q))])
X.update(Z); table(W + "/rd2.txt", ["main 50", "main 200"])
for n in ("main 50", "main 200"): z = np.isnan(X[n]) & np.isfinite(X["one look"]); print(n, "unfinished first depth, the one look stands in:", z.sum()); X[n][z] = X["one look"][z]
c = np.array(cost); print("positions %d; mean moves %.1f, pairs %.0f, quiescence nodes over the moves %.0f, over the pairs %.0f" % (len(c), *c.mean(0)))
FF = np.tanh(F2 / 500); FF = np.c_[FF, FF ** 3]   # the formula: logistic on 28 numbers, half the sample each way
def formula(m, t, cols):
    """A fitted value (cp) for each position of m, from the other half."""
    out = np.full(N, np.nan); A = np.c_[np.ones(N), FF[:, cols]]
    for h in (0, 1):
        a, b = m & (fold != h), m & (fold == h); w = np.zeros(A.shape[1]); R = np.eye(len(w)) * .1
        for _ in range(30): p = sig(A[a] @ w); w -= np.linalg.solve((A[a] * (p * (1 - p))[:, None]).T @ A[a] + R, A[a].T @ (p - t[a]) + R @ w)
        out[b] = 400 * (A[b] @ w)
    return out
S_ = ["one look", "quiescence", "moves", "moves+q", "replies", "replies+q", "fit one look", "fit moves", "fit replies", "main 50", "main 200", "main 300", "main 1000", "main 5000"]
for g, gm in G.items():
    for j in "BS":
        m = gm & ~skip & np.isfinite(T[j]) & np.all([np.isfinite(X[n]) for n in S_ if not n.startswith("fit")], 0) & np.isfinite(F2).all(1)
        # which columns: one look = value and quiescence; moves = + best move; replies = all
        X["fit one look"] = formula(m, T[j], [0, 14]); X["fit moves"] = formula(m, T[j], [0, 1, 2, 9, 13, 14, 15, 16, 23, 27]); X["fit replies"] = formula(m, T[j], list(range(28)))
        r0 = cross(one("stored"), [1.], m, T[j], sq)[0][m]; base = cross(mix("one look"), [.4, 1., .6], m, T[j], sq)[0][m]; top = cross(mix("main 5000"), [.4, 1., .6], m, T[j], sq)[0][m]
        print(f"\n== {g}, judge {j}, n {m.sum()}, label rmse {r0.mean() ** .5:.4f}\n{'':14}{'alone %':>9}{'blend %':>9}{'less one look':>26}  share of what 5,000 nodes bring")
        for n in S_:
            a = cross(one(n), [1.], m, T[j], sq)[0][m]; b = cross(mix(n), [.4, 1., .6], m, T[j], sq)[0][m]; s0, sb, sm, st = boot(r0, b, base, top); d = 100 * (sb - sm) / s0; h = (sm - sb) / (sm - st)
            print(f"{n:14}{100 * (a.mean() / r0.mean() - 1):+9.1f}{100 * (b.mean() / r0.mean() - 1):+9.1f}{100 * (b - base).mean() / r0.mean():+8.1f} [{np.percentile(d, 2.5):+.1f}, {np.percentile(d, 97.5):+.1f}]  {100 * (base - b).sum() / (base - top).sum():5.0f}% [{100 * np.percentile(h, 2.5):.0f}, {100 * np.percentile(h, 97.5):.0f}]")
