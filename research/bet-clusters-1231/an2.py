"""an2.py: test 2 b. Does the net tell the inside of a family from its outside?"""
import json, glob, numpy as np, chess
from sklearn.linear_model import Ridge
from sklearn.model_selection import GroupKFold
from acts import acts
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); g = np.random.default_rng(2)
R = {json.loads(l)['id']: json.loads(l)['seed'] for f in glob.glob('fam.[0-9]') for l in open(f)}; G2 = {tuple(map(int, l.split()[:2])): tuple(map(float, l.split()[2:])) for f in glob.glob('gap.?') for l in open(f)}
row = []; Fm, Fb = [], []
for i, q in R.items():
    for k, z in enumerate([dict(q['base'], kind='base')] + q['nb']):
        if q['m'] in z['j'] and q['b'] in z['j'] and z['kind'] in ('base', 'sib', 'two', 'king', 'pawn', 'pair', 'far2', 'far4'):
            m, b = z['j'][q['m']], z['j'][q['b']]; s = G2[i, k]; row.append((i, q['game'], q['men'] >= 23, z['kind'] in ('far2', 'far4'), sg(b[0] / 82) - sg(m[0] / 82), sg(b[1] / 88) - sg(m[1] / 88), sg(s[1] / 142) - sg(s[0] / 142)))
            for u, L in ((q['m'], Fm), (q['b'], Fb)): x = chess.Board(z['fen']); x.push_uci(u); L.append(x.fen())
A, v = acts(Fm + Fb); n = len(row); A = A.astype(np.float32) / 127; X = A[n:] - A[:n]; st = sg(v[:n] / 142) - sg(v[n:] / 142)   # values are the opponent's: high after m = m bad = b better
fam = np.unique([r[0] for r in row], return_inverse=True)[1]; game = np.unique([r[1] for r in row], return_inverse=True)[1]; mid = np.array([r[2] for r in row]); P, O, S = (np.array([r[k] for r in row]) for k in (4, 5, 6)); J = (P + O) / 2
def cen(x): c = np.bincount(fam); return x - (np.stack([np.bincount(fam, x[:, j]) for j in range(x.shape[1])], 1) / c[:, None])[fam] if x.ndim > 1 else x - (np.bincount(fam, x) / c)[fam]
def auc(score, lab, sel):
    """mean over families of the share of (inside, outside) pairs in the right order; 95% by game"""
    T = {}
    for f in np.unique(fam[sel]):
        k = (fam == f) & sel; i, o = k & (lab >= .03), k & (lab <= -.01)
        if i.any() and o.any(): d = score[i][:, None] - score[o][None]; T.setdefault(game[k][0], []).append(((d > 0) + .5 * (d == 0)).mean())
    a = np.array([sum(t) for t in T.values()]); c = np.array([len(t) for t in T.values()]); q = g.integers(0, len(a), (2000, len(a))); return '%.3f [%.3f, %.3f] (%d families)' % (a.sum() / c.sum(), *np.percentile(a[q].sum(1) / c[q].sum(1), [2.5, 97.5]), c.sum())
def ridge(y):
    Xc, yc = cen(X), cen(y); p = np.zeros(n)
    for a, b in GroupKFold(8).split(Xc, groups=game):
        best = None
        for al in (30, 100, 300, 1000, 3000):
            e = 0
            for a2, b2 in GroupKFold(3).split(a, groups=game[a]): e += ((Ridge(alpha=al, fit_intercept=False).fit(Xc[a[a2]], yc[a[a2]]).predict(Xc[a[b2]]) - yc[a[b2]]) ** 2).sum()
            if best is None or e < best[0]: best = e, al
        p[b] = Ridge(alpha=best[1], fit_intercept=False).fit(Xc[a], yc[a]).predict(Xc[b])
    return p
print(n, 'rows', len(np.unique(fam)), 'families; judged gap: inside %.2f outside %.2f; sd within a family %.3f' % ((J >= .03).mean(), (J <= -.01).mean(), cen(J).std()))
p = ridge(J); sh = J.copy()
for f in np.unique(fam): k = np.where(fam == f)[0]; sh[k] = g.permutation(J[k])
ps = ridge(sh); w = g.standard_normal(X.shape[1]) / X.shape[1] ** .5; z = cen(X) @ w; z = z / z.std() * J.std() * .10 ** .5 ; pl = z + cen(sh) * .9 ** .5; pp = ridge(pl)
print('out of fold, share of the within-family gap foretold: ridge %.1f%%, static value %.1f%% (its best line), planted (10%% there) %.1f%%, shuffled %.1f%%' % tuple(100 * (1 - ((cen(a) - cen(b)) ** 2).sum() / (cen(a) ** 2).sum()) for a, b in ((J, p), (J, st * (cen(st) @ cen(J)) / (cen(st) @ cen(st))), (pl, pp), (sh, ps))))
for ph, s in (('middle game', mid), ('endings', ~mid), ('all', mid | True)):
    print('==', ph)
    for nm, sc, lb in (('static value', st, J), ('F, 25,000 nodes after each', S, J), ('ridge on the inner numbers', p, J), ('static value + ridge', st + p, J), ('ridge, shuffled gaps', ps, sh), ('ridge, planted', pp, pl), ('one judge on the other', P, O), ('static on that judge', st, O)): print(f'  {nm:30s}', auc(sc, lb, s))
def dist(a, b): return np.sqrt(((a - b) ** 2).sum(1))
Am = A[:n]; base = {f: np.where(fam == f)[0][0] for f in np.unique(fam)}; o = np.array([base[f] for f in fam]); d = dist(Am, Am[o]); r = dist(Am, Am[g.permutation(n)])
print('distance in the inner numbers after m, seed to neighbour: inside %.2f, outside %.2f; two random boards %.2f' % (np.median(d[(d > 0) & (J >= .03)]), np.median(d[(d > 0) & (J <= -.01)]), np.median(r)))
