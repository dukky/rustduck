#!/usr/bin/env python3
"""Second reading (no bar): what part of the error of a label can be foretold from simple facts of the position? learn.py DATA WORK
And the same for the gap between teacher and label. Ridge on 60 facts, fitted on one half, read on the other, strength fixed."""
import io, contextlib, numpy as np
with contextlib.redirect_stdout(io.StringIO()): from an import *
V = dict(P=1, N=3, B=3, R=5, Q=9, K=0)
def facts(f):
    b, s, c = f.split()[:3]; g = {}; r = 7; x = 0
    for ch in b:
        if ch == "/": r -= 1; x = 0
        elif ch.isdigit(): x += int(ch)
        else: g[x, r] = ch; x += 1
    o = []; n = {k: [sum(v == k for v in g.values()), sum(v == k.lower() for v in g.values())] for k in "PNBRQ"}
    for k in "PNBRQ": o += [n[k][0] - n[k][1], n[k][0] + n[k][1]]
    K = [next(q for q, v in g.items() if v == k) for k in "Kk"]
    def side(w):
        me, op, up = ("P", "p", 1) if w else ("p", "P", -1); ps = [q for q, v in g.items() if v == me]; os = [q for q, v in g.items() if v == op]; fs = [q[0] for q in ps]
        ad = lambda q: q[1] if w else 7 - q[1]
        pas = [ad(q) for q in ps if not any(abs(z[0] - q[0]) < 2 and (z[1] - q[1]) * up > 0 for z in os)]
        k = K[0 if w else 1]; z = K[1 if w else 0]
        return [len(pas), max(pas, default=0), sum(fs.count(a) > 1 for a in fs), sum(a - 1 not in fs and a + 1 not in fs for a in fs), sum(ad(q) for q in ps), sum(abs(q[0] - k[0]) < 2 and 0 < (q[1] - k[1]) * up < 3 for q in ps), ad(k), abs(k[0] - 3.5),
                sum(v.isupper() == w and v.upper() in "NBRQ" and max(abs(q[0] - z[0]), abs(q[1] - z[1])) < 4 for q, v in g.items()), len(set(range(8)) - set(fs))]
    a, d = side(True), side(False); o += [x - y for x, y in zip(a, d)] + [x + y for x, y in zip(a, d)]
    block = sum(v == "P" and g.get((q[0], q[1] + 1)) == "p" for q, v in g.items()); opp = float(abs(K[0][0] - K[1][0]) > 3)
    bc = [[(q[0] + q[1]) & 1 for q, v in g.items() if v == k] for k in "Bb"]; ocb = float(len(bc[0]) == len(bc[1]) == 1 and bc[0] != bc[1])
    return o + [block, opp, ocb, 1. if s == "w" else -1., sum(c.count(k) for k in "KQ") - sum(c.count(k) for k in "kq")]
def learn(y, F, m):
    out = np.zeros(N)
    for h in (0, 1):
        a, b = m & (fold != h), m & (fold == h); mu, sd = F[a].mean(0), F[a].std(0) + 1e-9; A = np.c_[np.ones(a.sum()), (F[a] - mu) / sd]; R = np.eye(A.shape[1]) * 30; R[0, 0] = 0
        out[b] = np.c_[np.ones(b.sum()), (F[b] - mu) / sd] @ np.linalg.solve(A.T @ A + R, A.T @ y[a])
    return out
print("share of the squared error of each label that simple facts foretell (and its size, x 1e-4)")
for g, gm in G.items():
    for j in "BS":
        m = gm & ~skip & np.isfinite(T[j]); ix = np.where(m)[0]; F0 = np.zeros((N, 35)); F0[ix] = [facts(fen[i]) for i in ix]
        v = P("main"); dec = v * (1 - v) * 4; ph = F0[:, 3] + F0[:, 5] + F0[:, 7] + F0[:, 9]
        F = np.c_[F0, v, (v - .5) ** 3, (v - .5) * ph, (v - .5) * F0[:, 1], (v - .5) * F0[:, 32], (v - .5) * F0[:, 30], dec, F0[:, :10:2] * dec[:, None], F0[:, 10:20] * dec[:, None]]
        row = []
        for n in ("stored", "blend main", "blend ap32h-s2", "blend mean of 6", "main", "ap32h-s2"):
            f = mix(n[6:]) if n.startswith("blend") else one(n); x0 = [.4, 1., .6] if n.startswith("blend") else [1.]; p = np.full(N, np.nan)
            for h in (0, 1): q = fit(lambda q: sq(f(q, m & (fold != h)), T[j][m & (fold != h)]).mean(), x0); p[m & (fold == h)] = f(q, m & (fold == h))
            e = np.where(m, T[j] - p, 0); l = learn(e, F, m); a, b = (e[m] ** 2), ((e - l)[m] ** 2); c = rng.integers(0, len(a), (1000, len(a))); z = 1 - b[c].sum(1) / a[c].sum(1)
            row.append(f"{n}: {100 * (1 - b.sum() / a.sum()):.1f}% [{100 * np.percentile(z, 2.5):.1f}, {100 * np.percentile(z, 97.5):.1f}] of {1e4 * a.mean():.1f}")
        print(f"{g}, judge {j}, n {m.sum()}: " + "; ".join(row))
