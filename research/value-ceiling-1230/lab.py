"""lab.py: squared error (x1e4, expected score) of the net, of quiescence and of small searches against the outside engines at the study's tree positions, and after moving 7% and 100% towards each search."""
import numpy as np, glob
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
n = len(open('../netgain/nodefens.txt').read().splitlines()); T = np.full((n, 2), np.nan)
for f in glob.glob('../netgain/truth.?'):
    for l in open(f):
        w = l.split()
        if len(w) == 3: T[int(w[0])] = float(w[1]), float(w[2])
y = sg(T / [82, 88]).mean(1)
def err(v):
    k = np.linspace(.002, .02, 91); e = [((sg(v * x) - y[ok]) ** 2).mean() * 1e4 for x in k]; i = int(np.argmin(e)); return e[i], 1 / k[i]
R = {k: np.array([l.split()[1:] for l in open(f'lab.{k}')], float) for k in (100, 200, 500, 5000)}
ok = np.isfinite(y) & np.all([np.isfinite(r).all(1) for r in R.values()], 0) & (np.abs(R[100][:, 0]) < 1500); print(ok.sum(), 'positions')
s = R[100][ok, 0]; e0 = err(s)[0]; print('net %.1f (scale %.0f)' % err(s)); print('quiescence %.1f (scale %.0f)' % err(R[100][ok, 1]))
for k, r in R.items():
    v = np.clip(r[ok, 2], -3000, 3000); print(f'search {k}: %.1f (scale %.0f)' % err(v), f'; 7% of the way {100 * (1 - err(s + .07 * (v - s))[0] / e0):.1f}% less than the net, 20% {100 * (1 - err(s + .2 * (v - s))[0] / e0):.1f}%')
