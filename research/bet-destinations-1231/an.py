"""an.py DIR NET PRE ARM...: gains beyond the base readout, in % of the unchanged value's squared error. J quiet positions (all, quiet, tactical), N tree nodes, T held-out games by source.
Every arm's readout (r ridge, m small layer) is the one better on `tune`. ARM may be a comma list, averaged in gains. Last: differences deep - others."""
import sys, os, numpy as np
D, net, pre, arms = sys.argv[1], sys.argv[2], sys.argv[3].strip('-') and sys.argv[3], sys.argv[4:]
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
def scale(v, y):
    lo, hi = 5e-4, 5e-2; g = .618; f = lambda k: ((sg(v * k) - y) ** 2).mean()
    for _ in range(35):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return (lo + hi) / 2
H = np.loadtxt(f'{D}/{pre}held.txt'); part, src, game, hv, ht, htac = H.T; rng = np.random.default_rng(1)
S = {}
for n in 'JN':
    tr = f'{D}/{pre}truth.{n}'; t = np.loadtxt(tr) if os.path.exists(tr) else np.array([float(l.split('\t')[0]) for l in open(f'{D}/{n}.tsv')])
    v = np.loadtxt(f'{D}/{n}.{net}'); tac = np.loadtxt(f'{D}/{n}.tac').astype(bool); cl = np.arange(len(t)) if n == 'J' else np.array([int(l.split('\t')[0]) for l in open(f'{D}/Nfull.tsv')])
    S[n] = (t, v, tac, cl)
def boots(cl, B=1000):
    u, i = np.unique(cl, return_inverse=True); W = rng.multinomial(len(u), np.ones(len(u)) / len(u), B); return i, W, len(u)
sets = {}
for n, (t, v, tac, cl) in S.items():
    for nm, m in (('J all', None), ('J quiet', ~tac), ('J tactical', tac)) if n == 'J' else (('N all', None), ('N quiet', ~tac), ('N tactical', tac)): sets[nm] = (n, np.ones(len(t), bool) if m is None else m)
te = part == 2
for s, nm in ((0, 'T own'), (1, 'T lc0')): sets[nm] = ('T', te & (src == s)); sets[nm + ' quiet'] = ('T', te & (src == s) & (htac == 0))
S['T'] = (ht, hv, htac.astype(bool), game + 1e8 * src)
def load(arm):
    X = {n: np.loadtxt(f'{D}/{pre}{arm}.{n}') for n in 'JNT'}; tu = part == 1; e = []
    for c in (0, 1): e.append(sum(((sg(scale(hv[m] + X['T'][m, c], ht[m]) * (hv[m] + X['T'][m, c])) - ht[m]) ** 2).mean() for m in (tu & (src == 0), tu & (src == 1))))
    c = int(e[1] < e[0]); return {n: X[n][:, c] for n in X}, 'rm'[c], e
A = {a: [load(x) for x in a.split(',')] for a in ['base'] + arms}
for a in A: print(a, 'readout', ''.join(x[1] for x in A[a]), 'tune x1e4', ' '.join('%.4f/%.4f' % (1e4 * x[2][0], 1e4 * x[2][1]) for x in A[a]))
print('%-14s' % 'set', *['%22s' % a.split(',')[0] for a in A])
res = {}
for nm, (n, m) in sets.items():
    t, v, _, cl = S[n]; t, v, cl = t[m], v[m], cl[m]; i, W, nu = boots(cl)
    def err(e): w = v + e; return (sg(scale(w, t) * w) - t) ** 2
    e0 = err(0 * v); E = {a: np.mean([err(x[0][n][m]) for x in A[a]], 0) for a in A}; b0 = W @ np.bincount(i, e0, nu); o = []
    B = {a: W @ np.bincount(i, E['base'] - E[a], nu) / b0 * 100 for a in A}
    for a in A:
        if a == 'base': o.append('%+6.2f (%.3f)' % (100 * (1 - E[a].mean() / e0.mean()), 1e3 * e0.mean())); continue
        g = 100 * (E['base'].mean() - E[a].mean()) / e0.mean(); lo, hi = np.percentile(B[a], [2.5, 97.5]); o.append('%+6.2f [%+.2f, %+.2f]' % (g, lo, hi))
    print('%-14s' % nm, *['%22s' % x for x in o], ' n=%d' % m.sum())
    if 'deep' in A:
        res[nm] = ' '.join('%s %+.2f [%+.2f, %+.2f];' % (a.split(',')[0], 100 * (E[a].mean() - E['deep'].mean()) / e0.mean(), *np.percentile(B['deep'] - B[a], [2.5, 97.5])) for a in A if a not in ('base', 'deep'))
for nm in res: print('deep less', nm, '|', res[nm])
