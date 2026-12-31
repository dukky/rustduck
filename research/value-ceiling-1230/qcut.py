"""qcut.py: reverse futility nodes that today's rule does not cut: if quiescence there is at or over beta + m, how often is the truth (5,000 nodes) under beta, against today's cuts?"""
import numpy as np
Z = np.load('fore.npz'); X, K, L = Z['X'], Z['K'], Z['L']; c = dict(zip('pos depth ply alpha beta thr raw ce se tb td ts clock pieces improving noisy a b'.split(), X.T)); q, v = L[:, 1], L[:, 2]
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); D = 100 * abs(sg(v / 128) - sg(c['beta'] / 128)); w = K & (abs(c['beta']) < 1500); cut = c['se'] >= c['thr']; bad = v < c['beta']; n = w.sum()
for dd in ((1, 1), (2, 2), (3, 4), (5, 7), (1, 7)):
    u = w & (c['depth'] >= dd[0]) & (c['depth'] <= dd[1]); a = u & cut; b = u & ~cut; print(f'depth {dd}: {u.sum()} nodes, {100 * (u & cut).sum() / u.sum():.0f}% cut, wrong {100 * bad[a].mean():.1f}%, cost per 100 cuts {100 * D[a & bad].sum() / a.sum():.0f}; not cut {b.sum()}, truth over beta {100 * (~bad)[b].mean():.0f}%')
    for m in (0, 25, 50, 100, 150, 200): t = b & (q >= c['beta'] + m); print(f'   quiescence over by {m}: {100 * t.sum() / b.sum():.0f}% of the uncut, wrong {100 * bad[t].mean():.1f}%, cost {100 * D[t & bad].sum() / t.sum():.0f}; with a sound capture {100 * c["noisy"][t].mean():.0f}%')
