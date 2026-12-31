#!/usr/bin/env python3
"""Squared error x 10,000 against the results of games, for nets and for the labels themselves, on our own held-out games (own) and the held-out Lc0 month (lc0r); and the best mix of our value with the stored score and with an outside net, fitted on the other half of the games (measuring only)."""
import gzip, numpy as np, os, sys
from score import sig, fit, boot
def rows(s):
    if s == "own":
        F = open("pos/own.fen").read().splitlines(); L = np.array([[int(x) for x in l.split()] for l in open("pos/own.lab")]); w = np.array([f.split()[1] == "w" for f in F]); return F, np.arange(len(F)) // 80, np.where(w, L[:, 0], -L[:, 0]).astype(float), np.where(w, L[:, 1] / 2, 1 - L[:, 1] / 2)
    R = [l.split("\t") for l in open("pos/lc0r.tsv").read().splitlines()]; return [r[1] for r in R], np.array([int(r[0]) for r in R]), np.array([float(r[3]) for r in R]), np.array([float(r[2]) for r in R])
if __name__ == "__main__":
    if not os.path.exists("pos/lc0r.tsv"):
        t = gzip.open("jud/t80.tsv.gz", "rt").read(); open("pos/lc0r.tsv", "w").write(t); open("pos/lc0r.fen", "w").write("\n".join(l.split("\t")[1] for l in t.splitlines()) + "\n"); sys.exit()
    for s in ("own", "lc0r"):
        F, g, sc, r = rows(s); h = g % 2; P = {}
        print(f"\n## {s}: {len(F)} positions, correlation of the stored score with the result {np.corrcoef(np.clip(sc, -1500, 1500), r)[0, 1]:.3f}")
        for e in ["(stored score)"] + sys.argv[1:]:
            v = sc if e[0] == "(" else np.array([0. if x == "-" else float(x) for x in open(f"st/{s}/{e}").read().split()]); v = v * (100 if np.abs(v).mean() < 20 else 1); y = np.empty(len(r))
            for a in (0, 1): y[h == a] = sig(v[h == a], fit(v[h != a], r[h != a]))
            P[e] = y
        lg = lambda y: np.log(np.clip(y, 1e-6, 1 - 1e-6) / (1 - np.clip(y, 1e-6, 1 - 1e-6))); b = 1e4 * (P["rd"] - r) ** 2
        def mix(E):
            X = np.stack([lg(P[e]) for e in E], 1); y = np.empty(len(r)); W = []
            for a in (0, 1):
                X1, t = X[h != a], r[h != a]; w = np.full(len(E), 1 / len(E))
                for _ in range(25): p = 1 / (1 + np.exp(-X1 @ w)); A = X1 * (p * (1 - p))[:, None]; w = w + np.linalg.solve(A.T @ A + 1e-6 * np.eye(len(w)), A.T @ (t - p))
                y[h == a] = 1 / (1 + np.exp(-X[h == a] @ w)); W.append(w)
            return y, np.mean(W, 0)
        for e in P: d = 1e4 * (P[e] - r) ** 2 - b; lo, hi = boot(d, g); print(f"  {e}: {(b + d).mean():.1f}  {d.mean():+.1f} [{lo:+.1f}, {hi:+.1f}]")
        for E in [("rd", "(stored score)")] + [("rd", e) for e in sys.argv[1:] if e != "rd"] + [("(stored score)", "triumviratus-9.0")]:
            y, w = mix(E); d = 1e4 * (y - r) ** 2 - b; lo, hi = boot(d, g); print(f"  best mix of {' + '.join(E)}: weights {np.round(w, 2)}  {d.mean():+.1f} [{lo:+.1f}, {hi:+.1f}]")
