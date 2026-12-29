"""fitpairs.py: do errors against clean outside values foretell games better than the validation loss? All pairs of our nets with 100k-node matches.
Line through zero from the fall of the error in % to Elo; scatter = rms residual with the game noise taken off; then each family of changes foretold with the others' line."""
import json, os, sys, io, contextlib, numpy as np
src = open('measure.py').read(); 
with contextlib.redirect_stdout(io.StringIO()): exec(src[:src.index('PA = [')])
SH = lambda n: n.replace('1229-', '').replace('1228-', '').replace('1226-', '').replace('1225-', '').replace('1224-', '').replace('1223-', '').replace('1222-', '').replace('data-', '').replace('inputs-', '').replace('test-', '').replace('kb64a-full', 'kb64a').replace('g18', 'g18')
AL = {'g18': 'h1024', 'h1536-g18': 'h1536'}
name = lambda n: AL.get(SH(n), SH(n)); FILL = {(88, 'dn'): 'experts', (120, 'bn'): 'expcont', (214, 'dn'): 'new', (214, 'bn'): 'old'}
rows = [l.rstrip().split('\t') for l in open('rank-nets.tsv')]; VL = {name(r[0]): float(r[10]) for r in rows[1:]}; VL['new'] = VL.pop('EMBED'); VL['old'] = VL['kb64a']
S = {n: ms(n) for n in val_ if n in qv}; NM = ('M0', 'M1', 'M2', 'M3')
print('error a net (x1e3):'); [print(f'{n:14s}', *['%.3f' % (1e3 * np.nanmean(S[n][m])) for m in NM], VL.get(n, '')) for n in sorted(S)]
fam = lambda a: 'relations' if any(t in a for t in ('wide', 'rel', 'new')) else 'data' if any(t in a for t in ('mix', 'own', 'old', 'newer', 'lc0', 'leela', 'alone', 'W6', 'arm10', 'finish')) else 'layout' if any(t in a for t in ('l5', 'q4', 'a-s', 'kb64a')) else 'size, head, length'
pairs = []
for r in json.load(open('ob.json')):
    if not r['dt'].startswith('N=10') or not r['elo'] or not float(r['pm'] or 0): continue
    n = int(r['dt'][2:]); a, b = (name(r[k]) if r[k] else FILL.get((r['i'], k), '') for k in ('dn', 'bn'))
    if 100000 <= n < 110000 and a in S and b in S: pairs.append((a, b, float(r['elo']) - 65 * np.log2(n / 1e5), float(r['pm']) / 1.96))
y_ = np.array([p[2] for p in pairs]); s_ = np.array([p[3] for p in pairs]); fm = np.array([fam(p[0]) for p in pairs]); X = {}
for m in NM: X[m] = np.array([100 * np.log(np.nanmean(S[b][m]) / np.nanmean(S[a][m])) for a, b, *_ in pairs])
X['val'] = np.array([100 * np.log(VL[b] / VL[a]) if a in VL and b in VL else np.nan for a, b, *_ in pairs]); rng = np.random.default_rng(3)
X['shuffled'] = rng.permutation(X['M1'])
def cl(x, y, w=None): return (x * y).sum() / (x * x).sum()
sc = lambda r, s: max(0, (r ** 2 - s ** 2).mean()) ** .5
print(len(pairs), 'pairs'); print('pair; Elo; fall of M0..M3 and val in %'); [print(f'{a:14s} {b:10s} {e:+6.1f}', *['%+6.2f' % X[m][i] for m in (*NM, 'val')]) for i, (a, b, e, s) in enumerate(pairs)]
big = np.abs(y_) > 5; nr = fm != 'relations'
print('measure: Elo a percent | scatter all; without relations; relations | right sign over 5 Elo | families foretold by the others: rms each, all')
for m in (*NM, 'val', 'shuffled'):
    x = X[m]; g = np.isfinite(x); c = cl(x[g], y_[g]); r = y_ - c * x; o = []; allr = []
    for f in sorted(set(fm)):
        te = g & (fm == f); tr = g & (fm != f); q_ = y_[te] - cl(x[tr], y_[tr]) * x[te]; o.append(f'{f} {sc(q_, s_[te]):.0f} (mean {q_.mean():+.0f})'); allr += list(q_ ** 2 - s_[te] ** 2)
    c2 = cl(x[g & nr], y_[g & nr])
    bs = []                                   # is the scatter really smaller than val's? resample pairs
    for _ in range(2000):
        i = rng.integers(0, len(y_), len(y_)); 
        if m in NM: bs.append(sc(y_[i] - cl(x[i], y_[i]) * x[i], s_[i]) - sc(y_[i] - cl(X['val'][i], y_[i]) * X['val'][i], s_[i]))
    print(f'{m:8s} {c:5.1f} | {sc(r[g], s_[g]):5.1f}; {sc((y_ - c2 * x)[g & nr], s_[g & nr]):5.1f}; {sc(r[g & ~nr], s_[g & ~nr]):5.1f} | {100 * np.mean((x * y_ > 0)[g & big]):.0f}% | ' + '; '.join(o) + f'; all {max(0, np.mean(allr)) ** .5:.1f}' + (f' | scatter less val\'s [{np.percentile(bs, 2.5):+.1f}, {np.percentile(bs, 97.5):+.1f}]' if bs else ''))
