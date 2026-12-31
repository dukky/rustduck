"""an_c.py need|report PRICE_SCOUT PRICE_TIE: part C, prices = main nodes per node of rel512c / lc0kb64. 'need' adds main's moves at the rules' costs to need.txt."""
import json, sys
import numpy as np
mode, PS, PT = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]); sys.argv = ['an.py']
import an
from an import V, T, X, at, best, ci, d, f3, ids, G, K, mv, rd, P, n
O = {o: rd(o) for o in ('rel512c', 'lc0kb64', 'noise', 'careful', 'rd10', 'hce')}; O['rd11'] = P['rd11.25000']; O['stockfish'] = P['stockfish-19.25000']; O['gaia'] = P['gaia-4.5.2.25000']; O['main25'] = {i: (mv[i][0], None) for i in mv}
def v(i, m): k = i + '|' + m; return 100 * np.mean(V[k]) if k in V else np.nan
A = [mv[i][2] for i in ids]; vA = np.array([v(i, m) for i, m in zip(ids, A)]); st = K[:, 0]
missing = set()
def rule(s, t, ps, pt, perm=None, quiet=False):
    s1 = [O[s][i][0] for i in ids]; t1 = [O[t][i][0] for i in ids]
    dis = np.array([a != b for a, b in zip(A, s1)]); act = np.array([0 if a == b else 1 if c == a else 2 if c == b else 3 for a, b, c in zip(A, s1, t1)])   # 1 main backed, 2 scout backed, 3 three answers
    if perm is not None: act = perm(act)
    vs = np.array([v(i, m) for i, m in zip(ids, s1)]); sw = np.where(dis, vs - vA, 0.); ok = ~np.isnan(np.where(act == 2, sw, 0.)); g = np.where(act == 2, np.where(ok, sw, 0.), np.where(act == 3, d, 0.))
    B = 100000 + 25000 * ps + 25000 * pt * dis.mean() + 400000 * (act == 3).mean(); q = max(0, (B - 100000 - 25000 * ps) / 400000)
    first = dis & (st == 0); rest = dis & (st == 1); w = first * min(1, q / max(first.mean(), 1e-9)) + rest * min(1, max(0, q - first.mean()) / max(rest.mean(), 1e-9)); left = max(0, q - dis.mean()); w = w + ~dis * left / (~dis).mean(); one = w * d
    mb = [T[i][at(T[i], B)][3] for i in ids]; o = np.zeros(n)
    for j, i in enumerate(ids):
        if mb[j] == A[j]: continue
        z = v(i, mb[j])
        if np.isnan(z): missing.add((i, mb[j]))
        else: o[j] = z - vA[j]
    return dict(act=act, sw=sw, g=g, B=B, one=one, o=o, dis=dis, skip=(~ok).sum())
def show(nm, s, t, ps, pt, perm=None):
    r = rule(s, t, ps, pt, perm); a, sw = r['act'], r['sw']; c = lambda k, z: f3(sub(z, a == k))
    print(f"{nm}: asks {r['dis'].mean():.3f}, deep {(a == 3).mean():.3f}, cost {r['B'] / 1000:.1f}k | switching if main backed ({(a == 1).sum()}) {c(1, sw)}, scout backed ({(a == 2).sum()}) {c(2, sw)}, three answers ({(a == 3).sum()}) {c(3, sw)} | deep: {c(1, d)}, {c(2, d)}, {c(3, d)}"
          f" | rule over main 100k {f3(ci(r['g']))} | over one observer {f3(ci(r['g'] - r['one']))} | over main at the same cost {f3(ci(r['g'] - r['o']))} | unjudged {r['skip']}", flush=True); return r
def sub(z, m):
    z, k = z[m], G[m]; b = ~np.isnan(z); z, k = z[b], k[b]
    if len(z) < 5: return (np.nan,) * 3
    u, k = np.unique(k, return_inverse=True); q = z.mean(); s = np.bincount(k, z - q); se = (s @ s * len(u) / (len(u) - 1)) ** .5 / len(z); return q, q - 1.96 * se, q + 1.96 * se
pairs = [('rel512c', 'lc0kb64', PS, PT), ('rel512c', 'lc0kb64', 1, 1), ('stockfish', 'gaia', 2, 2), ('stockfish', 'gaia', 1, 1), ('noise', 'lc0kb64', 1, 1), ('rel512c', 'noise', 1, 1), ('noise', 'careful', 1, 1), ('main25', 'lc0kb64', 0, 1)] + [(a, b, 1, 1) for a in ('rel512c', 'lc0kb64', 'rd11', 'rd10', 'hce') for b in ('rel512c', 'lc0kb64', 'rd11', 'rd10', 'hce') if a != b and (a, b) != ('rel512c', 'lc0kb64')]
if mode == 'need':
    for p in pairs: rule(*p)
    open('need.txt', 'w').writelines(f'{i}\t{m}\n' for i, m in sorted(missing)); print(len(missing), 'to judge'); sys.exit()
for p in pairs: show(f'{p[0]} + {p[1]} at {p[2]:.2f}/{p[3]:.2f}', *p)
r = rule('rel512c', 'lc0kb64', 1, 1); print('loss of main at the same cost', round(float(np.nanmean(100 * np.array([best[i] for i in ids]) - vA) - r['o'].mean()), 3), 'judgements missing', len(missing))
rep = spoil = 0
for j, i in enumerate(ids):
    if r['act'][j] == 2:
        a, b = V.get(i + '|' + A[j]), V.get(i + '|' + O['rel512c'][i][0])
        if a and b: rep += all(y - x >= .05 for x, y in zip(a, b)); spoil += all(x - y >= .05 for x, y in zip(a, b))
print('switches: repairs of 5 points both judges see', rep, 'spoiled', spoil)
band = np.array([int(min(2, k[13] * 3)) * 5 + int(k[8] * 4.999) for k in K]); rng = np.random.default_rng(5)
def perm(a):
    a = a.copy()
    for b in np.unique(band): j = np.where((band == b) & (a > 0))[0]; a[j] = rng.permutation(a[j])
    return a
show('shuffled tie-breaker', 'rel512c', 'lc0kb64', 1, 1, perm)
