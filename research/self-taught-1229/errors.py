"""errors.py DIR: consequential errors of the present net at the tree nodes of net-gain-1229 (files nodes-new-?.txt, truth.?, nodefens.txt, pos.txt).
Selects with one outside judge and measures with the other, so that the judge's own noise does not count as an error of the net."""
import sys, glob, numpy as np
d = sys.argv[1] + '/'
P = [l.rstrip('\n').split(';') for l in open(d + 'pos.txt')]
NF = [l.strip() for l in open(d + 'nodefens.txt')]; ix = {f: i for i, f in enumerate(NF)}; T = np.full((len(NF), 2), np.nan)
for f in glob.glob(d + 'truth.?'):
    for l in open(f):
        w = l.split()
        if len(w) == 3: T[int(w[0])] = [float(w[1]), float(w[2])]
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); Y = sg(T * np.array([1 / 82, 1 / 88]))
R = []
for f in sorted(glob.glob(d + 'nodes-new-?.txt')):
    for l in open(f):
        w = l.split(None, 13); i = ix[w[13].strip()]
        if np.isfinite(Y[i]).all() and abs(int(w[6])) <= 1500: R.append(({'Q': 0, 'N': 1, 'P': 2}[w[2]], int(w[3]), *map(int, w[5:13]), i, int(w[0])))
R = np.array(R); kind, dep = R[:, 0], R[:, 1]; be = R[:, 3]; raw = R[:, 4:6]; s = R[:, 9]; y = Y[R[:, 10]]; op = np.unique([P[p][4] for p in R[:, 11]], return_inverse=True)[1]
K = 1 / 173; v, o, B = sg(s * K), sg(raw[:, 0] / 190), sg(be * K); r = sg(raw[:, 1] * K); n = len(R); m = y.mean(1)
wr = lambda t: ((v >= B) != (t >= B)); c = [100 * np.abs(t - B) * wr(t) for t in (y[:, 0], y[:, 1], m)]
print(n, 'nodes; quiescence', round((kind == 0).mean(), 3), ' correlation of the two judges', round(np.corrcoef(y.T)[0, 1], 3), ' of the errors against them', round(np.corrcoef(y[:, 0] - v, y[:, 1] - v)[0, 1], 3))
print('share of nodes on the wrong side, by cost in hundredths (mean judge | both judges at least)')
for t in (0.01, 2, 5, 10, 20): print(f'  >= {t:5}: {100 * (c[2] >= t).mean():5.1f}%  | {100 * np.minimum(c[0], c[1]).__ge__(t).mean():5.1f}%   share of the total cost {100 * c[2][c[2] >= t].sum() / c[2].sum():4.0f}%')
q = kind == 0; N = kind == 1; mg = np.array([{1: 60, 2: 120, 3: 180, 4: 270, 5: 360, 6: 450, 7: 540}.get(x, 0) for x in dep])
print('by use: seen, acts %, acts wrongly at cost >= 5 (% of all nodes, both judges at least 5 in brackets)')
A = {'stand pat cuts': (q & (s >= be), 1), 'stand pat misses': (q & (s < be), 0), 'reverse futility': (N & (dep < 8) & (s - mg >= be), 1), 'null move entry': (N & (dep > 2) & (s >= be + 7), 1), 'futility': (N & (dep < 7) & (s + 75 + 50 * dep < be), 0)}
anyw = np.zeros(n, bool); both = anyw.copy()
for k, (f, hi) in A.items():
    g = lambda t: f & (((t < B) if hi else (t >= B)) & (np.abs(t - B) >= .05)); a = g(m); b = g(y[:, 0]) & g(y[:, 1]); anyw |= a; both |= b; print(f'  {k:18s} {100 * f.mean():5.1f}%  {100 * a.mean():4.1f}% ({100 * b.mean():4.1f}%)')
print(f'  any of them                {100 * anyw.mean():4.1f}% ({100 * both.mean():4.1f}%)')
print('select with one judge, measure with the other: cost >= 5')
for a in (0, 1):
    w = c[a] >= 5; b = 1 - a; e = y[:, a] - v; f = y[:, b] - v
    print(f'  judge {a}: {100 * w.mean():4.1f}% of nodes; own cost {c[a][w].mean():.1f}, by the other {c[b][w].mean():.1f}; other agrees on the side {100 * wr(y[:, b])[w].mean():.0f}%; error kept {100 * (f[w] * np.sign(e[w])).mean() / (np.abs(e[w])).mean():.0f}%; net too high in {100 * (e[w] < 0).mean():.0f}%; mean signed error x100, chosen {100 * f[w].mean():+.1f}, all {100 * f.mean():+.1f}')
print('share of the total cost (other judge) held by the top x% of nodes')
rng = np.random.default_rng(1); h = rng.random(op.max() + 1)[op] < .5
D, J = np.abs(v - B), np.abs(r - o); X = [D, J, q.astype(float), np.minimum(D, .2) ** 2, D * q, J * q, np.exp(-D / .05), J * np.exp(-D / .05), v * (1 - v), np.abs(v - r), (s < be) * q, (s < be) * 1., J * (s < be), v * (1 - v) * np.exp(-D / .1)]
X = np.c_[np.ones(n), np.array(X, float).T]; pr = np.zeros(n)
for tr, te in ((h, ~h), (~h, h)): pr[te] = X[te] @ np.linalg.lstsq(X[tr].T @ X[tr] + 1e-3 * np.eye(X.shape[1]), X[tr].T @ c[2][tr], rcond=None)[0]
for x in (1, 5, 10, 20, 30):
    z = int(n * x / 100); a = np.mean([c[1 - j][np.argsort(-c[j], kind='stable')[:z]].sum() / c[1 - j].sum() for j in (0, 1)]); b = c[2][np.argsort(-pr)[:z]].sum() / c[2].sum(); g = c[2][np.argsort(D)[:z]].sum() / c[2].sum(); u = c[2][np.argsort(-J)[:z]].sum() / c[2].sum()
    print(f'  top {x:2d}%: found by another judge {100 * a:3.0f}%; foretold without any search {100 * b:3.0f}%; nearest to the bound {100 * g:3.0f}%; two nets disagree most {100 * u:3.0f}%')
# Errors nothing repairs: a cut, a null move or a move left out. A stand pat below beta is not one, quiescence goes on and looks at captures.
def act(t): return sum(100 * np.abs(t - B) * (f & ((t < B) if hi else (t >= B))) for k, (f, hi) in A.items() if k in ('stand pat cuts', 'reverse futility', 'futility'))
z = [act(y[:, 0]), act(y[:, 1]), act(m)]; pz = np.zeros(n); X = np.c_[X, A['stand pat cuts'][0], A['reverse futility'][0], A['futility'][0], A['stand pat cuts'][0] * np.exp(-D / .05), A['reverse futility'][0] * np.exp(-D / .1), J * A['stand pat cuts'][0]]
for tr, te in ((h, ~h), (~h, h)): pz[te] = X[te] @ np.linalg.lstsq(X[tr].T @ X[tr] + 1e-3 * np.eye(X.shape[1]), X[tr].T @ z[2][tr], rcond=None)[0]
w = z[0] >= 5; e = y[:, 1] - v
print(f'unrepaired errors, cost >= 5: {100 * (z[2] >= 5).mean():.1f}% of nodes, {100 * z[2].sum() / c[2].sum():.0f}% of the whole cost; other judge agrees {100 * (z[1] > 0)[w].mean():.0f}%; net too high in {100 * (e[w] < 0).mean():.0f}%; mean signed error x100 {100 * e[w].mean():+.1f}')
for x in (5, 10, 20, 30): j = int(n * x / 100); print(f'  top {x:2d}%: found by another judge {100 * z[1][np.argsort(-z[0], kind="stable")[:j]].sum() / z[1].sum():3.0f}%; foretold without any search {100 * z[2][np.argsort(-pz)[:j]].sum() / z[2].sum():3.0f}%')
print('value moved a fifth of the way to judge 0, scored by judge 1: fall of squared error % | of wrong-side cost % | of unrepaired cost %  (95% by opening)')
def after(w):
    a = v + .2 * (y[:, 0] - v) * w; t = y[:, 1]; ds = np.log(a / (1 - a) * (1 - v) / v) / K; S2 = s + ds
    un = lambda S: 100 * np.abs(t - B) * ((q & (S >= be) & (t < B)) | (N & (dep < 8) & (S - mg >= be) & (t < B)) | (N & (dep < 7) & (S + 75 + 50 * dep < be) & (t >= B)))
    return ((v - t) ** 2, (a - t) ** 2), (100 * np.abs(t - B) * ((v >= B) != (t >= B)), 100 * np.abs(t - B) * ((a >= B) != (t >= B))), (un(s), un(S2))
Wt = rng.multinomial(op.max() + 1, np.ones(op.max() + 1) / (op.max() + 1), 300)[:, op]
def top(p, x=20): a = np.zeros(n, bool); a[np.argsort(-p, kind='stable')[:int(n * x / 100)]] = 1; return a
for name, w in (('all nodes', np.ones(n, bool)), ('a random fifth', rng.random(n) < .2), ('foretold fifth (whole cost)', top(pr)), ('foretold fifth (unrepaired)', top(pz)), ('realised errors (judge 0)', c[0] >= 5), ('realised unrepaired errors', z[0] >= 5)):
    o = []
    for a, b in after(w): bs = 100 * (1 - (Wt @ b) / (Wt @ a)); o.append(f'{100 * (1 - b.mean() / a.mean()):5.1f} [{np.percentile(bs, 2.5):.1f}, {np.percentile(bs, 97.5):.1f}]')
    print(f'  {name:30s} {100 * w.mean():5.1f}% of nodes   ' + ' | '.join(o))
# What the net itself can see: the position without its bound, depth or use.
import chess
val = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 99}; F = np.zeros((len(NF), 9))
for i, f in enumerate(NF):
    b = chess.Board(f); us = b.turn; hg = [0, 0]; big = [0, 0]; pin = 0
    for sq, p in b.piece_map().items():
        if p.piece_type == 6: continue
        at = b.attackers(not p.color, sq)
        if at and p.piece_type > 1 and (not b.attackers(p.color, sq) or min(val[b.piece_type_at(x)] for x in at) < val[p.piece_type]): hg[p.color == us] += 1; big[p.color == us] = max(big[p.color == us], val[p.piece_type])
        pin += b.is_pinned(p.color, sq)
    F[i] = *hg, *big, pin, sum(val[p.piece_type] for p in b.piece_map().values() if 1 < p.piece_type < 6), hg[0] > 0, hg[1] > 0, hg[0] > 0 and hg[1] > 0
G = F[R[:, 10]]; G = np.c_[np.ones(n), G, J, v, v * (1 - v), v * (1 - v) * G[:, 5], v * (1 - v) * G[:, 6], v * (1 - v) * G[:, 7], J * v * (1 - v)]
def fit(t):
    p = np.zeros(n)
    for a, b in ((h, ~h), (~h, h)): p[b] = G[b] @ np.linalg.lstsq(G[a].T @ G[a] + 1e-3 * np.eye(G.shape[1]), G[a].T @ t[a], rcond=None)[0]
    return p
pc, pu = fit(c[2]), fit(z[2])
print('foretold from the position alone: share of whole cost | of unrepaired cost')
for x in (5, 10, 20, 30, 50): print(f'  top {x:2d}%: {100 * c[2][top(pc, x)].sum() / c[2].sum():3.0f}% | {100 * z[2][top(pu, x)].sum() / z[2].sum():3.0f}%')
for name, w in (('position-only fifth (whole)', top(pc)), ('position-only fifth (unrepaired)', top(pu))): print(f'  {name:34s} fall of whole cost {100 * (1 - after(w)[1][1].mean() / after(w)[1][0].mean()):.1f}%, of unrepaired cost {100 * (1 - after(w)[2][1].mean() / after(w)[2][0].mean()):.1f}%')
hang = G[:, 7] > 0; e5 = c[2] >= 5; z5 = z[2] >= 5
print(f'an enemy piece hangs: {100 * hang.mean():.0f}% of nodes, {100 * hang[e5].mean():.0f}% of errors, {100 * hang[z5].mean():.0f}% of unrepaired ones')
