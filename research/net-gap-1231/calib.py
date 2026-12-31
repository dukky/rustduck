#!/usr/bin/env python3
"""How much of a net's error is only its scale? Error x 10,000 on quiet positions with one scale, with a scale for each count of men, with a bend (v and v|v|), and all with an offset for the side to move; fitted on the other half of the games."""
import numpy as np, sys
from score import load, sig, judge_scale, boot
def solve(X, t):
    w = np.r_[1.0, np.zeros(X.shape[1] - 1)]; s = lambda w: 1 / (1 + np.exp(-np.clip(X @ w, -40, 40)))
    for _ in range(40):
        p = s(w); A = X * (p * (1 - p))[:, None]; g = np.linalg.solve(A.T @ A + 1e-6 * np.eye(len(w)), A.T @ (t - p)); a = 1.0
        while np.mean((s(w + a * g) - t) ** 2) > np.mean((p - t) ** 2) and a > 1e-4: a /= 2
        w = w + a * g
    return w
KJ = judge_scale()
for p in ("lc0", "games"):
    d = load(p); T = (sig(d["a"], KJ[0]) + sig(d["b"], KJ[1])) / 2; Q = d["kind"] == "Q"; men = np.array([sum(c.isalpha() for c in f.split()[0]) for f in d["fen"]])
    for e in sys.argv[1:]:
        v = np.array([float(x) for x in open(f"st/{p}/{e}").read().split()]); v *= 100 if np.abs(v).mean() < 20 else 1; v = np.clip(v / np.abs(v).mean(), -8, 8)
        F = {"one scale": [v], "by men": [v, v * (men - 16) / 16, v * ((men - 16) / 16) ** 2], "bend": [v, v * np.abs(v)], "men, bend, tempo": [v, v * (men - 16) / 16, v * ((men - 16) / 16) ** 2, v * np.abs(v), np.ones(len(v))]}; o = []
        for n, X in F.items():
            X = np.stack(X, 1); y = np.empty(len(T))
            for h in (0, 1):
                m = Q & (d["half"] != h); i = np.flatnonzero(m)[:: max(1, m.sum() // 12000)]
                w = solve(X[i], T[i]); j = d["half"] == h; y[j] = 1 / (1 + np.exp(-np.clip(X[j] @ w, -40, 40)))
            o.append((n, 1e4 * (y - T)[Q] ** 2))
        print(p, e, "; ".join(f"{n} {x.mean():.1f}" for n, x in o), " gain of the last %.1f%% [%.1f, %.1f]" % ((100 * (o[-1][1] - o[0][1]).mean() / o[0][1].mean(),) + tuple(100 * boot(o[-1][1] - o[0][1], d["game"][Q]) / o[0][1].mean())))
