"""back.py: the score a cut hands back (stand pat, reverse futility): squared error x1e4 of simple forms, fitted on half of the openings, read on the other."""
import numpy as np
Z = np.load('fore.npz'); X, K, L = Z['X'], Z['K'], Z['L']; P = [l.split(';', 5)[4] for l in open('../netgain/pos.txt')]
c = dict(zip('pos depth ply alpha beta thr raw ce se tb td ts clock pieces improving noisy a b'.split(), X.T)); q, v = L[:, 1], L[:, 2]; sib = X[:, 51]; op = np.unique([P[int(p)] for p in c['pos']], return_inverse=True)[1]
fold = np.random.default_rng(1).permutation(op.max() + 1)[op] % 2; ok = (abs(c['beta']) < 1500) & (abs(v) < 3000) & (abs(c['se']) < 3000); sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
y = sg(v / 128); se, beta = c['se'], c['beta']; e = lambda p, w: 1e4 * ((sg(p / 128) - y) ** 2)[w].mean(); one = np.ones(len(v))
def fit(A, w):
    p = 0 * v; r = np.clip(v - se, -400, 400)
    for f in (0, 1): t = w & (fold == f); g = np.sqrt(sg(se[t] / 128) * (1 - sg(se[t] / 128)) + .02)[:, None] ** 1; p[w & (fold != f)] = A[w & (fold != f)] @ np.linalg.lstsq(A[t] * g, r[t] * g[:, 0], rcond=None)[0]
    return se + p
for nm, w0 in (('stand pat', ok & ~K & (se >= beta)), ('reverse futility', ok & K & (se >= c['thr']))):
    for s, w in (('all', w0), ('no sound capture', w0 & (c['noisy'] == 0)), ('sound capture', w0 & (c['noisy'] == 1))):
        d = se - beta; print(f'{nm}, {s}: {w.sum()}; today {e(se, w):.0f}; quiescence {e(np.maximum(q, se), w):.0f}; share of (value - bound):', *[f'{z}: {e(beta + z * d, w):.0f}' for z in (.5, .75, .9, 1, 1.1, 1.25, 1.5)], '; + constant %.0f' % e(fit(one[:, None], w), w), '; + theirs hanging %.0f' % e(fit(np.c_[one, c['b'] > 0, c['b'] > 1], w), w), '; + sound capture %.0f' % e(fit(np.c_[one, c['noisy'], c['b'] > 0, c['b'] > 1], w), w), f'; mean truth - value {np.clip(v - se, -500, 500)[w].mean():.0f}')
# whose error: wrong answers at stand pat, split
for s, w in (('stand pat', ok & ~K), ('reverse futility', ok & K)):
    D = 100 * abs(y - sg(beta / 128)); cut = se >= (beta if s == 'stand pat' else c['thr']); up = v >= beta
    print(s, f'cut though lost: {100 * (cut & ~up)[w].mean():.1f}% of nodes, cost {100 * (D * (cut & ~up))[w].mean():.1f}; not cut though won: {100 * (~cut & up)[w].mean():.1f}%, cost {100 * (D * (~cut & up))[w].mean():.1f}, of it left after quiescence {100 * (D * (~cut & up & (q < beta)))[w].mean():.1f}; quiescence over, truth under {100 * (D * (~cut & ~up & (q >= beta)))[w].mean():.1f}')
    for lo, hi in ((0, 25), (25, 50), (50, 100), (100, 200), (200, 9999)): t = w & cut & (se - beta >= lo) & (se - beta < hi); print(f'   cut {lo}-{hi} above: {100 * t.sum() / (w & cut).sum():.0f}% of cuts, wrong {100 * (~up)[t].mean() if t.any() else 0:.1f}%, cost {100 * (D * ~up)[t].sum() / w.sum():.1f}')
