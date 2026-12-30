#!/usr/bin/env python3
"""M2, frozen 30 December 2026 (first at a428acfe). Cost of a net's values that lie on the wrong side of the node's bound.

  NOT TO BE USED TO CHOOSE NETS. The first net measured with the frozen rule that was not in the fit, captures-s1 (test 219), was forecast at +80 and played -64. A net can learn
  what captures are worth, which quiescence finds out by itself, and win M2 with it. Kept so that its forecasts can go on being checked beside the others (forecast.py).

  m2.py fens OUT.fen                 the distinct positions, one a line, for `evalf` (rankpatch.py) of a build with the net
  m2.py measure VALUES [VALUES2]     M2 (x1000) of a net from its static values (engine units, side to move) in that order; with two files also what is forecast for the first against the second

Sample: m2-sample.tsv.gz, 31,446 nodes of 6,000 searches of 100,000 nodes from 3,000 game positions (500 openings), one node in 12,000 where the search reads the value. Never change it; a new sample is a new measure with another name.
Scale: one factor a net, expected score = 1/(1+exp(-k v)), k by golden section in [0.001, 0.05] for the least squared error against the truth of this sample.
M2: mean over nodes of |truth - bound| where value and truth lie on different sides of the bound (at or over counts as over), else 0.
Forecast: Elo at 100,000 nodes a move = SLOPE x 100 ln(M2 of the base / M2 of the net); SPREAD is the usual miss (one sigma, families left out), game noise not included."""
import gzip, os, sys, hashlib
import numpy as np
SHA = '31af4173435e3e7ce73b3888754509fefdb33c4b68d216bdbb9471d47fa4bd67'; SLOPE = 3.6; SPREAD = 8.6
HERE = os.path.dirname(os.path.abspath(__file__))
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
def sample():
    raw = gzip.open(HERE + '/m2-sample.tsv.gz').read()
    assert hashlib.sha256(raw).hexdigest() == SHA, 'the frozen sample has been changed'
    R = [l.split('\t') for l in raw.decode().splitlines()]; F = sorted({r[4] for r in R}); ix = {f: i for i, f in enumerate(F)}
    return np.array([int(r[0]) for r in R]), np.array([float(r[2]) for r in R]), np.array([float(r[3]) for r in R]), np.array([ix[r[4]] for r in R]), F
def scale(v, y):
    lo, hi = 1e-3, 5e-2; g = .618; f = lambda k: ((sg(v * k) - y) ** 2).mean()
    for _ in range(40):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return (lo + hi) / 2
def cost(v, B, y): a = sg(v * scale(v, y)); return np.abs(y - B) * ((a >= B) != (y >= B))
def forecast(c1, c2, op):
    g = 100 * np.log(c2.mean() / c1.mean()); rng = np.random.default_rng(1); n = op.max() + 1; W = rng.multinomial(n, np.ones(n) / n, 1000)[:, op]
    s = np.std(100 * np.log((W @ c2) / (W @ c1))); return g, s
if __name__ == '__main__':
    op, B, y, ix, F = sample()
    if sys.argv[1] == 'fens': open(sys.argv[2], 'w').writelines(f + '\n' for f in F); sys.exit()
    C = []
    for p in sys.argv[2:]:
        v = np.loadtxt(p); assert len(v) == len(F), (p, len(v), len(F)); C.append(cost(v[ix], B, y)); print(f'{p}: M2 {1e3 * C[-1].mean():.3f}')
    if len(C) == 2:
        g, s = forecast(*C, op); print(f'M2 falls by {g:+.2f}% +-{1.96 * s:.2f} (log); forecast at 100k nodes {SLOPE * g:+.0f} Elo, 95% about +-{1.96 * np.hypot(SPREAD, SLOPE * s):.0f} before game noise')
