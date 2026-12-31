"""an1.py: test 1 (do mistakes cluster) and the first half of test 2 (twins) from fam.*"""
import json, glob, numpy as np, collections, sys
from eng import ej
NEAR = ('sib', 'two', 'king', 'pawn', 'pair'); R = [json.loads(l) for f in glob.glob('fam.[0-9]*') for l in open(f) if l.endswith('\n')]; g = np.random.default_rng(1)
def loss(r, who='f'):
    d = r.get('l_' + who, 0.0)
    if d < .04: return d
    c = r['c']; m, t = r['r'][who][1], r['t_' + who]; return ej(c[t]) - ej(c[m])
bad = lambda r, who='f', t=.05: r.get('l_' + who, 0) >= t - .01 and loss(r, who) >= t
men = lambda F: sum(c.isalpha() for c in F.split()[0]); mid = lambda q: q['men'] >= 23
G = collections.defaultdict(list)
for r in R: G[r['seed']['game']].append(r)
GK = sorted(G); BI = g.integers(0, len(GK), (2000, len(GK))); gi = {k: i for i, k in enumerate(GK)}
def rate(sel, kinds, who='f', t=.05, w=0, C='ctl'):
    """per game: sum of family rates and number of families, for seeds and controls"""
    A = np.zeros((4, len(GK)))
    for r in R:
        for j, k in ((0, 'seed'), (2, C)):
            q = r[k]
            if not q or not sel(r['seed']): continue
            x = [bad(z, who, t) for z in q['nb'] if z['kind'] in kinds] if kinds != 'same' else [bad(q['same'], who, t)]
            if x: v = q['w'] if w else 1; A[j, gi[r['seed']['game']]] += v * np.mean(x); A[j + 1, gi[r['seed']['game']]] += v
    return A
def show(n, A):
    s = np.maximum(A.sum(1), 1e-12); B = A[:, BI].sum(2); a, c = 100 * s[0] / s[1], 100 * s[2] / max(s[3], 1e-9)
    with np.errstate(all='ignore'): q = (B[0] / B[1]) / (B[2] / B[3])
    lo, hi = np.nanpercentile(q[np.isfinite(q) | np.isinf(q)], [2.5, 97.5]) if s[1] and s[3] else (0, 0)
    print(f'  {n:34s} seeds {a:5.1f}% ({s[1]:.0f})  controls {c:4.1f}% ({s[3]:.0f})  ratio {a / max(c, 1e-9):5.1f} [{lo:.1f}, {hi:.1f}]')
if __name__ == '__main__':
    print(len(R), 'families', sum(r['ctl'] is not None for r in R), 'with a control', len(GK), 'games;', sum(len(r['seed']['nb']) + len((r['ctl'] or {'nb': []})['nb']) for r in R), 'neighbours')
    for ph, sel in (('middle game', mid), ('endings', lambda q: not mid(q)), ('all', lambda q: True)):
        print('==', ph); show('NEAR', rate(sel, NEAR)); show('NEAR against hard controls', rate(sel, NEAR, C='hard')); show('same position again', rate(sel, 'same'))
        for k in NEAR + ('one', 'far2', 'far4', 'g1', 'g3', 'g6'): show(k, rate(sel, (k,)))
        show('NEAR, loss >= 2', rate(sel, NEAR, t=.02)); show('NEAR, loss >= 10', rate(sel, NEAR, t=.10)); show('NEAR, weighted back', rate(sel, NEAR, w=1)); show('NEAR, F at 5,000 nodes', rate(sel, NEAR, 'f5'))
    print('== controls that must say no'); X = []
    for r in R:
        for k in ('seed', 'ctl'):
            if r[k]: X.append((mid(r['seed']), k, np.mean([bad(z) for z in r[k]['nb'] if z['kind'] in NEAR] or [0])))
    for ph in (True, False):
        v = np.array([x[2] for x in X if x[0] == ph]); n = sum(x[0] == ph and x[1] == 'seed' for x in X); q = []
        for _ in range(500): p = g.permutation(v); q.append(p[:n].mean() / max(p[n:].mean(), 1e-9))
        print('  shuffled', 'middle' if ph else 'endings', np.percentile(q, [2.5, 50, 97.5]).round(2))
    C = np.array([x[2] for x in X if x[1] == 'ctl']); q = []
    for _ in range(500): p = g.permutation(C); h = len(p) // 2; q.append(p[:h].mean() / max(p[h:].mean(), 1e-9))
    print('  half of the controls against half', np.percentile(q, [2.5, 50, 97.5]).round(2))
    print('== twins')
    for ph, sel in (('middle game', mid), ('endings', lambda q: not mid(q))):
        T = collections.Counter(); n = 0; same = [0, 0, 0]; tw = []; ins = []
        for r in R:
            q = r['seed']
            if not sel(q): continue
            n += 1; o = i = 0
            for z in q['nb']:
                if z['kind'] not in NEAR: continue
                if bad(z): same[0] += 1; same[1] += z['r']['f'][1] == q['m']; same[2] += z['r']['f'][1] == q['m'] and z['t_f'] == q['b']
                if q['m'] in z['j'] and q['b'] in z['j']: d = ej(z['j'][q['b']]) - ej(z['j'][q['m']]); o += d <= -.01; i += d >= .03; T[z['kind'], 'n'] += 1; T[z['kind'], 'out'] += d <= -.01; T[z['kind'], 'in'] += d >= .03
            tw.append(o > 0); ins.append(i > 0)
        se = lambda x: 1.96 * np.std(x) / len(x) ** .5
        print(f'  {ph}: {n} mistakes; twin near {100 * np.mean(tw):.0f} +-{100 * se(tw):.0f}%; another inside {100 * np.mean(ins):.0f} +-{100 * se(ins):.0f}%; both {100 * np.mean(np.array(tw) & np.array(ins)):.0f}%; of {same[0]} bad neighbours the same wrong move {same[1]}, and the same better one {same[2]}')
        print('   ', '; '.join(f"{k} both legal {T[k, 'n']}, inside {T[k, 'in'] / max(1, T[k, 'n']):.2f}, outside {T[k, 'out'] / max(1, T[k, 'n']):.2f}" for k in NEAR))
