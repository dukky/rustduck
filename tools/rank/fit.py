"""Does a measure predict Elo? Model as in docs/archive/net-screen-2026-12-22.md: Elo of a pair = slope x difference + quirk of each net + game noise."""
import json, sys
import numpy as np
M = json.load(open('measures.json')); R = json.load(open('ob.json'))
FILL = {(88, 'dn'): '1223-experts', (120, 'bn'): '1223-experts', (214, 'dn'): 'EMBED', (214, 'bn'): '1223-kb64a-full'}
REL = ('wide', 'rel', 'EMBED')
DATA = ('mix', 'data', 'leela', 'alone', 'W6', 'arm10')
pairs = []
for r in R:
    if not r['dt'].startswith('N=10') or not r['elo'] or float(r['pm'] or 0) == 0: continue
    a, b = (r[k] or FILL.get((r['i'], k), '') for k in ('dn', 'bn'))
    n = int(r['dt'][2:])
    if a in M and b in M and a != b and n < 110000 and n >= 100000:
        e = float(r['elo']) - 65 * np.log2(n / 1e5)      # skip and h16 were played at equal time, 5 to 7% more nodes
        pairs.append((a, b, e, float(r['pm']) / 1.96, r['i']))
def fit(ps, key, boot=None):
    nets = sorted({x for p in ps for x in p[:2]}); ix = {n: i for i, n in enumerate(nets)}
    x = np.array([M[a][key] - M[b][key] for a, b, *_ in ps]); y = np.array([p[2] for p in ps]); s = np.array([p[3] for p in ps])
    A = np.zeros((len(ps), len(nets)))
    for i, p in enumerate(ps): A[i, ix[p[0]]] = 1; A[i, ix[p[1]]] = -1
    best = None
    for tau in np.arange(0, 60, .1):
        C = np.diag(s ** 2) + tau ** 2 * A @ A.T; W = np.linalg.inv(C); v = x @ W @ x
        k = x @ W @ y / v if v > 0 else 0; r = y - k * x
        ll = -.5 * (np.linalg.slogdet(C)[1] + r @ W @ r)
        if best is None or ll > best[0]: best = (ll, tau, k, v ** -.5 if v > 0 else 0)
    return best
groups = {'all': pairs, 'without relation inputs': [p for p in pairs if not any(t in p[0] for t in REL)],
          'data and target changes': [p for p in pairs if any(t in p[0] for t in DATA)], 'relation inputs only': [p for p in pairs if any(t in p[0] for t in REL)]}
for g, ps in groups.items():
    if len(ps) < 4: continue
    print(f'\n{g}: {len(ps)} pairs, {len({x for p in ps for x in p[:2]})} nets')
    for key in ('order', 'val', 'soft', 'child', 'regret', 'first2', 'first5', 'cutoff', 'quiet', 'shuffled'):
        ll, tau, k, se = fit(ps, key)
        x = np.array([M[a][key] - M[b][key] for a, b, *_ in ps]); y = np.array([p[2] for p in ps])
        sgn = np.mean((x * y < 0)[np.abs(y) > 5]) if (np.abs(y) > 5).any() else float('nan')
        u = np.median(np.abs(x)) or 1
        print(f'  {key:9s} pair scatter {tau * 2 ** .5:5.1f} Elo  loglik {ll:7.1f}  slope {k * u:+6.1f} ± {1.96 * se * u:.1f} per median difference  right sign (|Elo|>5) {100 * sgn:.0f}%')
def family(p):
    a = p[0]
    if any(t in a for t in REL): return 'relations'
    if any(t in a for t in DATA): return 'data and target'
    if any(t in a for t in ('l5', 'q4', '-a-s', 'kb64a')): return 'king layout'
    return 'size, heads, length'
print('\nEach family predicted with the slope of the others: rms error, game noise removed (Elo)')
fam = sorted({family(p) for p in pairs})
for key in ('order', 'val', 'child', 'soft'):
    o = []
    for f in fam:
        tr = [p for p in pairs if family(p) != f]; te = [p for p in pairs if family(p) == f]
        if len(tr) < 4: continue
        k = fit(tr, key)[2]; r = np.array([p[2] - k * (M[p[0]][key] - M[p[1]][key]) for p in te]); s = np.array([p[3] for p in te])
        o.append(f'{f} ({len(te)}): {max(0, (r ** 2 - s ** 2).mean()) ** .5:.1f}, mean {r.mean():+.1f}')
    print(f'  {key:6s}', '; '.join(o))
if '-v' in sys.argv:
    for a, b, e, s, i in pairs: print(i, a, b, f'{e:+.1f} ± {1.96 * s:.1f}', *(f'{k} {M[a][k] - M[b][k]:+.3f}' for k in ('order', 'soft', 'child', 'val')))
