"""valloss.py DIR LAB: validation loss (x1000, best scale) of nets' static values (one a line) on the 200,000 val-g19 positions, exactly as tools/rank/measure.py of tactical-rank-1229 does it."""
import sys, glob, os, numpy as np
sg = lambda x: 1 / (1 + np.exp(-x)); L = np.array([l.split() for l in open(sys.argv[2])], float); s = np.where(L[:, 2] == 1, -1, 1); t = .5 * (.5 + (L[:, 1] / 2 - .5) * s) + .5 * sg(L[:, 0] * s / 400)
for f in sorted(glob.glob(sys.argv[1] + '/*.v')):
    v = np.loadtxt(f); lo, hi = 1e-4, 2e-2; g = .618; h = lambda k: float(((sg(v * k) - t) ** 2).mean())
    for _ in range(40):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if h(a) < h(b): hi = b
        else: lo = a
    print(os.path.basename(f)[:-2], '%.4f' % (1e3 * h((lo + hi) / 2)))
