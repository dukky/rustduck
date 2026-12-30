"""fitpairs2.py [after the first run: tests 218, 219 and the calm nodes L1, L2 (where the mover attacks nothing worth taking) were added]: the comparison again after the audit of 29 December: explicit families, both nets of a pair named by hash (pairs.tsv), the right old net, all measures on the same frozen samples. Printed also with the old mistakes one at a time."""
import csv, gzip, os, sys, numpy as np, m2
op, B, y, ix, F = m2.sample(); NF = [l.strip() for l in open('nodefens.txt')]; at = {f: i for i, f in enumerate(NF)}; nod = np.array([at[F[i]] for i in ix])
kind = np.array([l.split('\t')[1] for l in gzip.open('m2-sample.tsv.gz', 'rt')]); q = kind == 'Q'
Q = [l.rstrip('\n').split('\t') for l in gzip.open('m0-sample.tsv.gz', 'rt')]; qt = np.array([float(r[0]) for r in Q]); qa = {l.strip(): i for i, l in enumerate(open('qfens.txt'))}; qi = np.array([qa[r[1]] for r in Q])
import chess
val1 = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 99}
def takes(f):   # the mover attacks something worth taking: undefended, or worth more than the attacker
    b = chess.Board(f); us = b.turn
    for sq, p in b.piece_map().items():
        if p.color == us or p.piece_type == 6: continue
        at = b.attackers(us, sq)
        if at and (not b.attackers(not us, sq) or min(val1[b.piece_type_at(x)] for x in at) < val1[p.piece_type]): return True
    return False
calm = ~np.array([takes(f) for f in F])[ix]
def load(p): return np.array([float(l) for l in open(p) if not l.startswith('info')])
C = {}
def ms(n):
    if n in C: return C[n]
    if not os.path.exists(f'nets-out/{n}.qfens'): return None
    v = load(f'nets-out/{n}.nodefens')[nod]; w = load(f'nets-out/{n}.qfens')[qi]; c = m2.cost(v, B, y); o = {'M0': (m2.sg(w * m2.scale(w, qt)) - qt) ** 2, 'M1': (m2.sg(v * m2.scale(v, y)) - y) ** 2, 'M2': c, 'M3': c[q], 'L1': ((m2.sg(v * m2.scale(v, y)) - y) ** 2)[calm], 'L2': m2.cost(v[calm], B[calm], y[calm])}; C[n] = o; return o
al = {'g18': 'h1024', 'h1536-g18': 'h1536', 'kb64a-full': 'kb64a', 'EMBED': 'new'}
VL = {}
for r in csv.DictReader(open('rank-nets.tsv'), delimiter='\t'): n = r['net'].split('-', 1)[-1] if r['net'] != 'EMBED' else 'EMBED'; n = n.replace('data-', '').replace('inputs-', '').replace('test-', ''); VL[al.get(n, n)] = float(r['val'])
new_ = dict(l.split() for l in open('val/loss.txt')); print('validation loss, checked: new', VL['new'], new_['new'], '| old', new_['old'], '(was kb64a', VL['kb64a'], ') | outscale', new_['outscale'], 'expcont', VL['expcont'], 'experts', VL['experts'])
VL['old'] = float(new_['old']); VL['outscale'] = float(new_['outscale'])
for n in ("captures-s1", "net-alone-s2", "h16-s2"): VL[n] = float(new_[n])
P = [r for r in csv.DictReader(open('pairs.tsv'), delimiter='\t')]; use = [r for r in P if ms(r['dev']) and ms(r['base'])]; print(len(use), 'pairs of', len(P), '; no file here for', [(r['test'], r['dev'], r['base']) for r in P if r not in use])
NM = ('M0', 'M1', 'M2', 'M3', 'L1', 'L2', 'val'); sc = lambda r, s: max(0, (r ** 2 - s ** 2).mean()) ** .5; cl = lambda x, e: (x * e).sum() / (x * x).sum()
def table(use, VL, title, show=False):
    e = np.array([float(r['elo']) - 65 * np.log2(float(r['nodes']) / 1e5) for r in use]); s = np.array([float(r['pm']) / 1.96 for r in use]); fm = np.array([r['family'] for r in use]); X = {}
    for m in NM: X[m] = np.array([100 * np.log((VL[r['base']] / VL[r['dev']]) if m == 'val' else ms(r['base'])[m].mean() / ms(r['dev'])[m].mean()) for r in use])
    rng = np.random.default_rng(3); X['shuffled'] = rng.permutation(X['M2']); fs = sorted(set(fm)); big = abs(e) > 5
    if show: print('test dev base Elo; fall in %:', *NM); [print(f"{r['test']:4s} {r['dev']:14s} {r['base']:9s} {e[i]:+6.1f}", *['%+6.2f' % X[m][i] for m in NM], r['family']) for i, r in enumerate(use)]
    print(f'\n{title}: {len(use)} pairs\nmeasure   Elo a %  scatter  without relations | right sign over 5 | families left out: rms (mean miss)')
    def out(x, i=slice(None)):
        r2 = np.zeros(len(e))
        for f in fs: te = fm == f; r2[te] = e[te] - cl(x[~te], e[~te]) * x[te]
        return r2
    res = {}
    for m in (*NM, 'shuffled'):
        x = X[m]; c = cl(x, e); r = e - c * x; o = out(x); nr = fm != 'relations'; res[m] = (c, sc(o, s))
        print(f'{m:8s} {c:7.1f}  {sc(r, s):6.1f}  {sc((e - cl(x[nr], e[nr]) * x)[nr], s[nr]):6.1f}            | {100 * np.mean((x * e > 0)[big]):3.0f}% | ' + '; '.join(f'{f} {sc(o[fm == f], s[fm == f]):.0f} ({o[fm == f].mean():+.0f})' for f in fs) + f'; all {sc(o, s):.1f}')
    # is the difference real? resample groups of pairs that share a net, whole
    par = {}
    def fd(a):
        while par.setdefault(a, a) != a: a = par[a]
        return a
    base = np.array([r['base'] for r in use]); ub = sorted(set(base)); D = {m: ([], []) for m in NM[:-1]}
    for _ in range(4000):
        i = np.concatenate([np.flatnonzero(base == b) for b in rng.choice(ub, len(ub))])
        if len(set(fm[i])) < 3: continue
        def both(x):
            xi, ei, fi, si = x[i], e[i], fm[i], s[i]; a = sc(ei - cl(xi, ei) * xi, si); r2 = np.array([]); s2 = np.array([])
            for f in set(fi): te = fi == f; r2 = np.append(r2, ei[te] - cl(xi[~te], ei[~te]) * xi[te]); s2 = np.append(s2, si[te])
            return a, sc(r2, s2)
        v = both(X['val'])
        for m in D: w = both(X[m]); D[m][0].append(w[0] - v[0]); D[m][1].append(w[1] - v[1])
    for m in D: print(f'{m} less val: scatter [{np.percentile(D[m][0], 2.5):+.1f}, {np.percentile(D[m][0], 97.5):+.1f}], families left out [{np.percentile(D[m][1], 2.5):+.1f}, {np.percentile(D[m][1], 97.5):+.1f}] (by baseline)')
    return res
old30 = [r for r in use if r['test'] not in ('218', '219')]; no = [r for r in use if r['test'] != '219']
table(use, VL, 'all pairs, the capture net with them', True)
table(no, VL, 'without the capture net')
print('\nTests 218 and 219 foretold by each measure with the line of the pairs before them (Elo):')
e = np.array([float(r['elo']) - 65 * np.log2(float(r['nodes']) / 1e5) for r in old30]); f = lambda r, m: 100 * np.log((VL[r['base']] / VL[r['dev']]) if m == 'val' else ms(r['base'])[m].mean() / ms(r['dev'])[m].mean())
for t in ('218', '219'):
    r = next(r for r in use if r['test'] == t); print(t, r['dev'], 'played', r['elo'], '+-' + r['pm'], '|', *[f"{m} {f(r, m):+.1f}% -> {cl(np.array([f(x, m) for x in old30]), e) * f(r, m):+.0f};" for m in NM])
