"""foretell.py: what at a stand-pat or reverse futility node foretells the error of the value there (nodes.?, nl.?)? Fitted on half of the openings, read on the other half, both ways; 95% by opening."""
import numpy as np, sys
from sklearn.ensemble import HistGradientBoostingRegressor as GB
P = [l.rstrip('\n').split(';') for l in open('../netgain/pos.txt')]; X = []; K = []; L = []; FEN = []
for k in (0, 1):
    N = open(f'nodes.{k}').read().splitlines(); M = open(f'nl.{k}').read().splitlines(); assert len(N) == len(M), (len(N), len(M))
    for a, b in zip(N, M):
        if 'nan' in b: continue
        h, f = a.split(' | '); w = h.split(); X.append(w[:1] + w[2:]); K.append(w[1] == 'R'); L.append(b.split()[1:]); FEN.append(f)
X = np.array(X, float); K = np.array(K); L = np.array(L, float)
c = dict(zip('pos depth ply alpha beta thr raw ce se tb td ts clock pieces improving noisy a b'.split(), X.T)); own = X[:, 18:23]; sh = X[:, 23:39]; anc = X[:, 39:51].reshape(-1, 4, 3); sib = X[:, 51:55]; nul = X[:, 55]
st, q, v = L.T; ok = (abs(c['beta']) < 1500) & (abs(v) < 3000) & (abs(c['se']) < 3000); op = np.unique([P[int(p)][4] for p in c['pos']], return_inverse=True)[1]
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); S = 128.; y = sg(v / S); se = c['se']; beta = c['beta']
rng = np.random.default_rng(1); fold = rng.permutation(op.max() + 1)[op] % 2; W = rng.multinomial(op.max() + 1, np.ones(op.max() + 1) / (op.max() + 1), 1000)
def ci(num, den):    # ratio of sums by opening
    a = np.bincount(op, num, op.max() + 1); b = np.bincount(op, den, op.max() + 1); r = (W @ a) / (W @ b); return num.sum() / den.sum(), 1.96 * r.std()
sl = lambda m: np.sqrt(sg(m / S) * (1 - sg(m / S)) + .02)
r = np.clip(v - se, -400, 400); one = np.ones(len(v))
cl = lambda x, m: np.clip(x, -m, m)
base = np.c_[one, cl(se, 600) / 100, cl(se - beta, 300) / 100, abs(cl(se - beta, 300)) / 100, c['pieces'] / 32, (c['tb'] > 0)]
good = lambda j: anc[:, j, 0] < 90000
res = np.stack([np.where(good(j), cl(anc[:, j, 1] - anc[:, j, 0], 300), 0) * (-1 if j % 2 == 0 else 1) for j in range(4)], 1) / 100      # what the hash table knew of the ancestors' errors, from our side
dif = np.stack([np.where(good(j), cl((-anc[:, j, 0] if j % 2 == 0 else anc[:, j, 0]) - c['ce'], 300), 0) for j in range(4)], 1) / 100   # the ancestors' values against ours
grp = {'own five entries, new weights': own / 500, 'larger tables (pawn, own, their pieces)': sh[:, :3] / 500, 'move two back; last two moves': sh[:, 3:5] / 500, 'threatened pieces': sh[:, 5:6] / 500, 'material': sh[:, 6:7] / 500, 'pawns and kings': sh[:, 7:8] / 500,
       'exact position': sh[:, 8:9] / 500, 'learning from captures too': sh[:, 9:13] / 500, 'learning from quiescence': sh[:, 13:16] / 500, 'all tables': np.c_[own, sh] / 500,
       'ancestors: errors known to the hash table': res, 'ancestors: their values': dif, 'last sibling, last at this ply': np.c_[cl(sib[:, 0], 300) / 100, sib[:, 0] != 0, cl(sib[:, 2], 300) / 100], 'fifty-move count': np.c_[c['clock'] / 20, c['clock'] * se / 5000]}
grp['all of these'] = np.concatenate([np.c_[own, sh] / 500, res, dif, grp['last sibling, last at this ply'], grp['fifty-move count']], 1)
grp['shuffled (control)'] = grp['all of these'][rng.permutation(len(v))]
grp['threats: capture there, ours and theirs hanging'] = np.c_[c['noisy'], c['a'], c['b'], c['noisy'] * (c['b'] > 0), c['improving'], nul]
def lin(A, w, lam=3.):
    p = np.zeros(len(v))
    for f in (0, 1): t = w & (fold == f); Z = A[t] * sl(se[t])[:, None]; p[w & (fold != f)] = A[w & (fold != f)] @ np.linalg.solve(Z.T @ Z + lam * np.eye(A.shape[1]), Z.T @ (r[t] * sl(se[t])))
    return p
def gbm(A, w):
    p = np.zeros(len(v))
    for f in (0, 1): t = w & (fold == f); g = GB(max_iter=250, learning_rate=.05, max_leaf_nodes=24, min_samples_leaf=150, l2_regularization=5.).fit(A[t], r[t], sample_weight=sl(se[t]) ** 2); u = w & (fold != f); p[u] = g.predict(A[u])
    return p
e2 = lambda p: (sg((se + p) / S) - y) ** 2
def table(nm, w):
    b = lin(base, w); e0 = e2(b); raw = e2(0 * b); print(f'\n{nm}: {w.sum()} nodes; squared error x1e4 of the value {1e4 * raw[w].mean():.0f}, after a rescaling that knows the bound {1e4 * e0[w].mean():.0f}; of the quiescence value {1e4 * ((sg(q / S) - y) ** 2)[w].mean():.0f}')
    o = {'rescaled': b}
    for g, A in grp.items():
        p = lin(np.c_[base, A], w); m, s = ci(((e0 - e2(p)) * w), e0 * w); o[g] = p; print(f'  {g:48s} less {100 * m:+5.1f} +-{100 * s:.1f}%')
    F = np.c_[base, *[grp[g] for g in grp if 'shuffled' not in g and g != 'all of these'], c['depth'], c['ply'], cl(c['td'], 20), cl(c['ts'] - se, 300)]
    p = gbm(F, w); m, s = ci((e0 - e2(p)) * w, e0 * w); o['trees on everything'] = p; print(f'  {"trees on everything":48s} less {100 * m:+5.1f} +-{100 * s:.1f}%'); p = gbm(base, w); m, s = ci((e0 - e2(p)) * w, e0 * w); print(f'  {"trees on the rescaling alone":48s} less {100 * m:+5.1f} +-{100 * s:.1f}%')
    return o
Q, R = ok & ~K, ok & K & (se > c['thr'] - 250); calm = c['noisy'] == 0
out = {}
for nm, w in (('stand pat', Q), ('stand pat, no sound capture', Q & calm), ('reverse futility (value not hopeless)', R), ('reverse futility, no sound capture', R & calm)): out[nm] = table(nm, w)
# decisions at as many cuts as today
B = sg(beta / S); D = 100 * abs(y - B)
def dec(nm, w, cut0, thr, miss):
    n = int((cut0 & w).sum()); print(f'\n{nm}: {w.sum()} nodes, {100 * n / w.sum():.1f}% cut; cost of wrong answers per 100 nodes'); c0 = None
    for g, p in [('today', 0 * v)] + list(out[nm].items()):
        z = np.where(w, se + p - thr, -1e9); i = np.argsort(-z, kind='stable'); cut = np.zeros(len(v), bool); cut[i[:n]] = 1
        if g == 'today': cut = cut0 & w
        bad = D * (cut & (y < B)) + (D * (~cut & ((q >= beta) != (y >= B))) if miss else 0)
        if c0 is None: c0 = bad
        m, s = ci((c0 - bad) * w, c0 * w); print(f'  {g:48s} {100 * bad[w].mean():6.2f}  less {100 * m:+5.1f} +-{100 * s:.1f}%')
for nm, w in (('stand pat', Q), ('stand pat, no sound capture', Q & calm)): dec(nm, w, se >= beta, beta, True)
for nm, w in (('reverse futility (value not hopeless)', R), ('reverse futility, no sound capture', R & calm)): dec(nm, w, se >= c['thr'], c['thr'], False)
# what a cut hands back: truth against (value - bound)
print('\nscore handed back by a cut: mean truth above the bound, by the value above the bound (centipawns), and squared error of handing back beta + share x (value - beta)')
for nm, w in (('stand pat', Q & (se >= beta)), ('reverse futility', R & (se >= c['thr']))):
    d = se - beta; print(nm, *[f'{lo}-{hi}: {np.clip(v - beta, -500, 500)[w & (d >= lo) & (d < hi)].mean():.0f}/{np.median((v - beta)[w & (d >= lo) & (d < hi)]):.0f}' for lo, hi in ((0, 25), (25, 50), (50, 100), (100, 200), (200, 400), (400, 1500))])
    print('   ', *[f'{z}: {1e4 * ((sg((beta + z * d) / S) - y) ** 2)[w].mean():.1f}' for z in (0, .25, .5, .75, 1.)])
np.savez_compressed('fore.npz', X=X, K=K, L=L)
