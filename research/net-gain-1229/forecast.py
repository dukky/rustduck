#!/usr/bin/env python3
"""forecast.py NET BASE: forecasts for a match at 100,000 nodes a move, to be written into forecasts.tsv BEFORE it is played. Frozen 30 December 2026.
NET and BASE are prefixes of files with static values (one a line, engine units, side to move; `evalf` of rankpatch.py):
  P.m2 on the positions of `m2.py fens`, P.m0 on those of `forecast.py fens OUT` and, if there, P.val on val.fen of tactical-rank-1229 with val.lab beside this script.
Lines fitted to 35 pairs of our nets (fitpairs3-result.txt), the capture net included: Elo a % of fall in the error (100 ln base/net) and the usual miss when a family is left out.
M0 error on 10,000 quiet game positions against outside engines; val the validation loss; M2 void, see m2.py."""
import gzip, os, sys, numpy as np, m2
H = os.path.dirname(os.path.abspath(__file__)); Q = [l.rstrip('\n').split('\t') for l in gzip.open(H + '/m0-sample.tsv.gz', 'rt')]
LINE = {'M0': (4.5, 13.1), 'val': (20.5, 14.8), 'M2': (3.6, 8.6)}
if sys.argv[1] == 'fens': open(sys.argv[2], 'w').writelines(r[1] + '\n' for r in Q); sys.exit()
t = np.array([float(r[0]) for r in Q]); op, B, y, ix, F = m2.sample()
def val(p):
    L = np.array([l.split() for l in open(H + '/val.lab')], float); s = np.where(L[:, 2] == 1, -1, 1); u = .5 * (.5 + (L[:, 1] / 2 - .5) * s) + .5 * m2.sg(L[:, 0] * s / 400); v = np.loadtxt(p + '.val'); return (m2.sg(v * m2.scale(v, u)) - u) ** 2
def one(p):
    a, b = np.loadtxt(p + '.m0'), np.loadtxt(p + '.m2'); assert len(a) == len(Q) and len(b) == len(F)
    o = {'M0': ((m2.sg(a * m2.scale(a, t)) - t) ** 2).mean(), 'M2': m2.cost(b[ix], B, y).mean()}
    if os.path.exists(p + '.val') and os.path.exists(H + '/val.lab'): o['val'] = val(p).mean()
    return o
a, b = one(sys.argv[1]), one(sys.argv[2])
for m, (k, s) in LINE.items():
    if m in a and m in b: g = 100 * np.log(b[m] / a[m]); print(f'{m}\t{1e3 * a[m]:.4f}\t{1e3 * b[m]:.4f}\t{g:+.2f}%\t{k * g:+.0f}\t+-{1.96 * s:.0f}' + ('\tvoid' if m == 'M2' else ''))
