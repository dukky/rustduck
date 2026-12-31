"""load.py: common tables. y = judges' expected score at the root, v = ours (fitted scale), e = v - y, loss from step 1 and 2, weights, part, opening, matching cells."""
import json, csv, glob, numpy as np, chess
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
es = lambda v: float((sg(v[0] / 82) + sg(v[1] / 88)) / 2)
POS = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('pos.tsv')}
S1 = {r['id']: r for f in glob.glob('s1.?') for r in map(json.loads, open(f))}
S2 = {r['id']: r for f in glob.glob('s2.?') for r in map(json.loads, open(f))}
for r in S2.values(): r['line'] = {x: q[0][2] for x, q in r['j'].items()}; r['j'] = {x: [q[0][0], q[1][0]] for x, q in r['j'].items()}
F = {int(r['id']): r for r in csv.DictReader(open('feats.csv'))}; NAMES = [k for k in next(iter(F.values())) if k != 'id']
ids = np.array(sorted(i for i in S1 if i in F)); X = np.array([[int(F[i][k]) for k in NAMES] for i in ids], float); col = {k: j for j, k in enumerate(NAMES)}
w = np.array([float(POS[i][3]) for i in ids]); held = np.array([int(POS[i][1]) for i in ids]) == 1; op = np.array([POS[i][2] for i in ids]); _, opi = np.unique(op, return_inverse=True)
fen = [POS[i][9] for i in ids]
yp, yo = (np.array([S1[i][k][0] for i in ids], float) for k in 'po'); m = np.array([S1[i]['m'][0] for i in ids], float)
y = (sg(yp / 82) + sg(yo / 88)) / 2
ks = np.linspace(40, 400, 181); K = ks[int(np.argmin([(w * (sg(m / k) - y) ** 2).sum() for k in ks]))]; v = sg(m / K); e = v - y
d1 = np.zeros(len(ids))
for j, i in enumerate(ids):
    k = S1[i]['k']
    if k: t = {x: es(z) for x, z in k.items()}; d1[j] = max(t.values()) - t[S1[i]['m'][1]]
loss = np.zeros(len(ids)); L2 = np.zeros(len(ids), bool); idx = {i: j for j, i in enumerate(ids)}
for i, r in S2.items():
    if i in idx: j = idx[i]; z = {x: es(q) for x, q in r['j'].items()}; loss[j] = (z[r['b']] - z[r['m']]) * (1 if r['big'] else 10); L2[j] = r['big']
npm = X[:, col['npm']]; cl = np.abs(y - .5); cap = X[:, col['captures']]
cell = np.digitize(npm, [20, 36, 50]) * 6 + np.digitize(cl, [.08, .22]) * 2 + (cap >= 3)
def boot(fn, sel, n=1000, seed=1):
    """95% interval of fn(weights) by opening line."""
    u = np.unique(opi[sel]); g = np.random.default_rng(seed); c = g.multinomial(len(u), np.ones(len(u)) / len(u), n); mp = np.zeros(opi.max() + 1, int); mp[u] = np.arange(len(u)); return np.percentile([fn(w * np.where(sel, q[mp[opi]], 0)) for q in c], [2.5, 97.5])
def excess(flag, out, W):
    """(share, excess share) of outcome out in the group: the group's sum less what turns outside it, in the same cell, have."""
    a = np.bincount(cell, W * out * ~flag, 24); n = np.bincount(cell, W * ~flag, 24); r = np.divide(a, n, out=np.zeros(24), where=n > 0); g = (W * out * flag); T = (W * out).sum()
    return g.sum() / T, (g - W * flag * r[cell]).sum() / T
