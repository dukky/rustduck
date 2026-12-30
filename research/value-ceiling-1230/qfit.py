"""qfit.py: does the cost of the answer quiescence gives (A, fixed in the document before use) foretell games better than the validation loss? Run in ~/netgain (its frozen sample, pairs and losses)."""
import csv, os, sys, numpy as np; sys.path.insert(0, '.'); import m2
op, B, y, ix, F = m2.sample(); D = os.path.expanduser('~/valceil/qn/'); sg = m2.sg
al = {'g18': 'h1024', 'h1536-g18': 'h1536', 'kb64a-full': 'kb64a', 'EMBED': 'new'}; VL = {}
for r in csv.DictReader(open('rank-nets.tsv'), delimiter='\t'): n = r['net'].split('-', 1)[-1] if r['net'] != 'EMBED' else 'EMBED'; n = n.replace('data-', '').replace('inputs-', '').replace('test-', ''); VL[al.get(n, n)] = float(r['val'])
new_ = dict(l.split() for l in open('val/loss.txt')); VL['old'] = float(new_['old']); VL['outscale'] = float(new_['outscale'])
for n in ('captures-s1', 'net-alone-s2', 'h16-s2'): VL[n] = float(new_[n])
C = {}
def ms(n):
    if n not in C:
        if not os.path.exists(D + n) or n not in VL: return None
        a = np.loadtxt(D + n)
        if len(a) != len(F): return None
        s, q = a[ix].T; k = m2.scale(q, y); up = np.where(s * k >= np.log(B / (1 - B)), 1, 0); ans = np.where(up == 1, sg(s * k), sg(q * k)); w = lambda z: abs(y - B) * ((z >= B) != (y >= B))
        C[n] = {'A': w(ans).mean(), 'E': ((sg(q * k) - y) ** 2).mean(), 'C': w(sg(q * k)).mean(), 'M2': m2.cost(s, B, y).mean(), 'val': VL[n]}
    return C[n]
P = list(csv.DictReader(open('pairs.tsv'), delimiter='\t')); use = [r for r in P if ms(r['dev']) and ms(r['base'])]; print(len(use), 'pairs; missing', [(r['test'], r['dev'], r['base']) for r in P if r not in use])
e = np.array([float(r['elo']) - 65 * np.log2(float(r['nodes']) / 1e5) for r in use]); s = np.array([float(r['pm']) / 1.96 for r in use]); fm = np.array([r['family'] for r in use]); cap = np.array([r['dev'] == 'captures-s1' for r in use])
X = {m: np.array([100 * np.log(ms(r['base'])[m] / ms(r['dev'])[m]) for r in use]) for m in ('A', 'E', 'C', 'M2', 'val')}; sc = lambda r, s: max(0, (r ** 2 - s ** 2).mean()) ** .5; cl = lambda x, e: (x * e).sum() / (x * x).sum()
print('test dev base Elo; fall in %:', *X); [print(f"{r['test']:4s} {r['dev']:14s} {r['base']:9s} {e[i]:+6.1f}", *['%+6.2f' % X[m][i] for m in X], r['family']) for i, r in enumerate(use)]
for nm, u in (('without captures-s1', ~cap), ('all', cap | True)):
    print(f'\n{nm}: {u.sum()} pairs: Elo a %, scatter, without relations, families left out')
    for m in X:
        x, z, t, f = X[m][u], e[u], s[u], fm[u]; o = z.copy(); nr = f != 'relations'
        for g in set(f): te = f == g; o[te] = z[te] - cl(x[~te], z[~te]) * x[te]
        print(f'  {m:4s} {cl(x, z):6.1f} {sc(z - cl(x, z) * x, t):6.1f} {sc((z - cl(x[nr], z[nr]) * x)[nr], t[nr]):6.1f} {sc(o, t):6.1f}   ' + '; '.join(f'{g} {sc(o[f == g], t[f == g]):.0f}' for g in sorted(set(f))) + (f'   captures-s1 foretold {cl(X[m][~cap], e[~cap]) * X[m][cap][0]:+.0f}, played {e[cap][0]:+.0f}' if cap.any() else ''))
