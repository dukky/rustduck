#!/usr/bin/env python3
"""A witness that is no engine: 200,000 positions of our own newest self-play that no net of ours was trained on (val-g19), against the games' results. Loss (squared, x 10,000) of each net, scale fitted on the other half; all and by kind; results.py NET ..."""
import numpy as np, sys, multiprocessing as mp
from score import sig, fit, boot
from where import f
if __name__ == "__main__":
    F = open("pos/own.fen").read().splitlines(); L = np.array([[int(x) for x in l.split()] for l in open("pos/own.lab")]); g = np.arange(len(F)) // 80; half = g % 2
    print("third column of the labels:", np.bincount(L[:, 2])); X = {}
    for e in sys.argv[1:]:
        v = np.array([0. if x == "-" else float(x) for x in open(f"st/own/{e}").read().split()]); X[e] = v * (100 if np.abs(v).mean() < 20 else 1)
    w = np.array([x.split()[1] == "w" for x in F]); r = np.where(w, L[:, 1] / 2, 1 - L[:, 1] / 2); L[:, 0] = np.where(w, L[:, 0], -L[:, 0]); c = np.corrcoef(X["rd"], r)[0, 1]; print("correlation of our value with the result", round(c, 3)); s = L[:, 0].astype(float)
    with mp.Pool(2) as p: R = p.map(f, F, chunksize=1000)
    ks = fit(s, r); print("scale of the stored score on results", round(ks))
    for name, t in (("result", r), ("stored score of our 5,000-node search", sig(s, ks))):
        E = {}
        for e, v in X.items():
            y = np.empty(len(F))
            for h in (0, 1): y[half == h] = sig(v[half == h], fit(v[half != h], t[half != h]))
            E[e] = 1e4 * (y - t) ** 2
        print(f"\n## against the {name}\n| kind | share | ours | " + " | ".join(X) + " |")
        for k, b in [(None, None), ("castled", "opposite wings"), ("castled", "other"), ("blocked pawn pairs", "0-1"), ("blocked pawn pairs", "2-3"), ("blocked pawn pairs", "4+"), ("phase", "18-24"), ("phase", "8-17"), ("phase", "0-7"), ("passed pawns", "2+"), ("pieces on a king's ring", "2")]:
            m = np.ones(len(F), bool) if k is None else np.array([x[k] == b for x in R]); c = []
            for e in X:
                d = E[e] - E["rd"]; lo, hi = boot(d[m], g[m]); c.append(f"{d[m].mean():+.1f} [{lo:+.1f}, {hi:+.1f}]")
            print(f"| {k or 'all'} {b or ''} | {100 * m.mean():.0f}% | {E['rd'][m].mean():.1f} | " + " | ".join(c) + " |")
