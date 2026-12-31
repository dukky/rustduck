"""an_b.py need PASS.. | an_b.py PASS..: part B. 'need' writes need.txt; the report gives readings 1 to 5 and the planted check. Imports the judged values of an.py."""
import glob, json, math, sys
import numpy as np
want = sys.argv[1] == 'need'; PS = sys.argv[2 if want else 1:]; sys.argv = ['an.py']
import an
from an import V, best, grp, mv, CP
D = [l.rstrip('\n').split('\t') for p in PS for l in open(f'outb/{p}.txt')]
if want:
    from chesslib import Board
    X = {x['id']: x for x in an.X}; r = set(); end = json.load(open('ends.json'))
    for w in D:
        ms = set(w[6:12])
        if len(ms) > 1:
            for m in ms:
                k = w[0] + '|' + m
                if k in V: continue
                b = Board(X[w[0]]['at']); b.make(b.from_uci(m))
                if b.legal(): r.add(w[0] + '\t' + m + '\n')
                else: end[k] = 1.0 if b.in_check() else 0.5
    json.dump(end, open('ends.json', 'w')); open('need.txt', 'w').writelines(sorted(r)); print(len(r), 'to judge'); sys.exit()
val = lambda i, m: 100 * np.mean(V[i + '|' + m])
rows, C, N, G, F, ch, I = [], [], [], [], [], [], []; miss = 0; loss = []
for w in D:
    m = w[6:12]; i = w[0]
    try: v = [0.] * 6 if len(set(m)) == 1 else [val(i, z) for z in m]
    except KeyError: miss += 1; continue
    I.append(i); rows.append(v); C.append(int(w[1])); N.append(int(w[2])); G.append(grp(i)); F.append([float(z) for z in w[4].split()]); ch.append([m[1] != m[0], m[2] != m[0], m[4] != m[3], m[5] != m[3], m[0] != m[3]])
v = np.array(rows).reshape(-1, 2, 3); C = np.array(C); N = np.array(N); F = np.array(F); ch = np.array(ch, float); g = np.unique(G, return_inverse=True)[1]; ng = g.max() + 1
def ci(z, s=slice(None)):
    z = np.asarray(z, float)[s]; k = g[s]; m = z.mean(); t = np.bincount(k, z - m, ng); u = len(np.unique(k)); se = math.sqrt((t @ t) * u / (u - 1)) / len(z); return m, m - 1.96 * se, m + 1.96 * se
f = lambda t, k=1: f'{t[0] * k:+.4f} [{t[1] * k:+.4f}, {t[2] * k:+.4f}]'
print(len(v), 'decisions', ng, 'games;', miss, 'left out for a missing judgement; decisions per search by class', [round(N[C == c].mean()) for c in range(4)])
e = v[:, :, 1:] - v[:, :, :1]                                   # effects: decision, seed, (cut, full)
L50 = np.nanmean([100 * best[i] - 100 * np.mean(V[i + '|' + m[1]]) for i, m in mv.items() if i + '|' + m[1] in V]); print('loss of a 50,000-node search, positions with a judged move:', round(L50, 3))
def chooser(s):
    a, b = v[:, 0], v[:, 1]; k = np.arange(len(v))
    pick = lambda x: np.where(x.max(1) > x[:, 0] + 1e-9, x.argmax(1), 0)
    cross = (b[k, pick(a)] - b[:, 0] + a[k, pick(b)] - a[:, 0]) / 2; same = (a.max(1) - a[:, 0] + b.max(1) - b[:, 0]) / 2; return cross, same
cross, same = chooser(0); tot = [0, 0]
for c in (0, 1, 2, 3, None):
    s = np.ones(len(v), bool) if c is None else C == c; print('\nclass', 'all (unweighted)' if c is None else ['3-4', '5-6', '7-8', '9+'][c], 'n', s.sum())
    print('  1 final move differs: cut', f(ci((ch[:, 0] + ch[:, 2]) / 2, s), 100), 'full', f(ci((ch[:, 1] + ch[:, 3]) / 2, s), 100), 'floor', f(ci(ch[:, 4], s), 100), 'arm less floor', f(ci(ch[:, :4].mean(1) - ch[:, 4], s), 100))
    for a, nm in enumerate(('cut', 'full')):
        x, y = e[:, 0, a], e[:, 1, a]; r = ci(x * y, s); var = (x[s].var() + y[s].var()) / 2; need = 7.85 * var / (.1 * r[0]) if r[0] > 0 else float('inf'); lo = 7.85 * var / (.1 * r[2]) if r[2] > 0 else float('inf')
        print(f'  2 {nm}: mean effect {f(ci((x + y) / 2, s))}; reproducible variance {f(r)} of {var:.4f}; 4 decisions needed {need:.3g} (at the upper end {lo:.3g})')
    print('  3 prize at one decision: known beforehand', f(ci(cross, s)), '; with luck', f(ci(same, s)))
    if c is not None: w = N[s].mean(); a, b = ci(cross * N, s), ci(same * N, s); print('  5 times decisions per search:', f(a), '; with luck', f(b))
rng = np.random.default_rng(3); pl = rng.random(len(v)) < .05; real = {}
for i, m in mv.items():
    if i + '|' + m[1] in V and i + '|' + m[5] in V: real[i] = val(i, m[5]) - val(i, m[1])
q = np.array([real.get(i, 0.) for i in I]); x, y = e[:, 0, 1].copy(), e[:, 1, 1].copy(); x[pl] = q[pl]; y[pl] = q[pl]
print('\nplanted: reproducible variance of full', f(ci(e[:, 0, 1] * e[:, 1, 1])), '->', f(ci(x * y)), '; true part put in', round(float((q * q * pl).mean()), 4))
