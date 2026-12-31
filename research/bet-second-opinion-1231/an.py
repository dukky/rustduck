"""an.py need | an.py [report]: part A. 'need' writes need.txt (moves of the main search still to judge); the report applies the rules of docs/bet-second-opinion-2026-12-31.md."""
import collections, gzip, json, math, os, sys
import numpy as np
sys.path.insert(0, '.')
from chesslib import phase_of
CP = [25000, 50000, 100000, 125000, 150000, 200000, 300000, 500000]
X = [json.loads(l) for l in gzip.open('pick.jsonl.gz', 'rt')]; SC = json.load(open('judge-scales.json')); SC = [SC['plentychess-8.0.0'], SC['obsidian-16.0']]
sig = lambda z: 1 / (1 + math.exp(-max(-40, min(40, z))))
def rd(n): return {w[0]: (w[1], None if w[2] == 'None' else float(w[2])) for w in (l.rstrip('\n').split('\t') for l in open(f'out/{n}.txt'))}
def at(its, n):
    k = [i for i, q in enumerate(its) if int(q[1]) <= n]; return k[-1] if k else 0
T = {}
for l in open('out/main.txt'):
    w = l.rstrip('\n').split('\t'); T[w[0]] = [q.split(':') for q in w[4].split()]
V = {}
for f in ('arch.txt', 'judged.txt'):
    if os.path.exists(f):
        for l in open(f):
            i, a, b = l.rstrip('\n').split('\t')
            if 'None' not in (a, b): V.setdefault(i, (1 - sig(int(a) / SC[0]), 1 - sig(int(b) / SC[1])))
mv = {i: [t[at(t, n)][3] for n in CP] for i, t in T.items()}
if sys.argv[1:] == ['need']:
    from chesslib import Board
    r = []; end = {}
    ob = [rd(o) for o in ('rel512c', 'lc0kb64', 'noise', 'careful', 'rd10', 'hce') if os.path.exists(f'out/{o}.txt')]
    if len(ob) < 6: ob = []
    for x in X:
        ms = set(mv[x['id']]) | {o[x['id']][0] for o in ob} - {'-'}
        if len(ms) < 2: continue
        for m in ms:
            k = x['id'] + '|' + m
            if k in V: continue
            b = Board(x['at']); b.make(b.from_uci(m))
            if b.legal(): r.append(x['id'] + '\t' + m + '\n')
            else: end[k] = 1.0 if b.in_check() else 0.5
    open('need.txt', 'w').writelines(r); json.dump(end, open('ends.json', 'w')); print(len(r), 'to judge;', len(end), 'moves end the game'); sys.exit()
for k, v in json.load(open('ends.json')).items(): V[k] = (v, v)
P = collections.defaultdict(dict)
for l in open('peers.txt'):
    e, i, m, s = l.rstrip('\n').split('\t'); P[e][i] = (m, None if s == 'None' else float(s))
def grp(k): p = k.split('|'); return '|'.join(p[:3] if p[0] == 'g' else p[:2])
val = lambda i, m: np.mean(V[i + '|' + m]) if i + '|' + m in V else None
best = collections.defaultdict(float)
for k, v in V.items(): best[k.rsplit('|', 1)[0]] = max(best[k.rsplit('|', 1)[0]], np.mean(v))
ids, G, d, lossA, lossB, traj = [], [], [], [], [], []
for x in X:
    i = x['id']; m = mv[i]
    if len(set(m)) == 1: v = [val(i, m[0])] * len(CP); known = v[0] is not None
    else: v = [val(i, z) for z in m]; known = True
    if known and any(z is None for z in v): print('missing', i); continue
    ids.append(i); G.append(grp(i)); d.append(0. if not known else v[-1] - v[2]); lossA.append(best[i] - v[2] if known else np.nan); lossB.append(best[i] - v[-1] if known else np.nan)
    traj.append(v if known else [np.nan] * len(CP))
d = np.array(d) * 100; lossA = np.array(lossA) * 100; lossB = np.array(lossB) * 100; traj = np.array(traj, float) * 100; n = len(ids); G = np.unique(G, return_inverse=True)[1]; ng = G.max() + 1
fen = {x['id']: x['at'] for x in X}; gap = rd('gap')
pr = lambda s: sig(max(-3000, min(3000, s)) / 150)            # our own scores as expected score; only to compare sizes
def known(i):
    t = T[i]; k = at(t, 100000); c = [q[3] for q in t[:k + 1]]; s = [float(q[2]) for q in t[:k + 1]]; m = c[-1]
    since = next((j for j in range(1, k + 1) if c[-1 - j] != m), k + 1); ch = sum(a != b for a, b in zip(c[4:], c[5:])); own = float(t[k][4]) / 1000; oth = float(t[k][5]) / 1000
    st25, st50 = float(mv[i][0] == m), float(mv[i][1] == m); p = pr(s[-1]); g = gap[i][1]; g = 9. if g is None else max(-.05, p - pr(g)); eg = math.exp(-g / .03); ph = phase_of(fen[i])
    prev = pr(s[max(0, k - 1)]); prev3 = pr(s[max(0, k - 3)])
    return [st25, st50, 1 / since, math.log1p(ch), own, oth, eg, math.exp(-g / .1), p, p * (1 - p), p - prev, abs(p - prev), abs(p - prev3), ph / 24, k / 20, own * own, (1 - st25) * eg, (1 - st25) * own, eg * own, eg / since, (1 - st25) * p * (1 - p), eg * p * (1 - p), own / since]
K = np.array([known(i) for i in ids]); KN = ['st25', 'st50', 'since']
def obs(o, perm=None):
    r = []
    for j, i in enumerate(ids):
        m, s = o.get(i, ('-', None)); m2 = mv[i][2]; f = float(m != m2); D = 0. if s is None else pr(s) - K[j, 8]
        r.append([f, D])
    r = np.array(r)
    if perm is not None: r = r[perm]
    f, D = r[:, 0], r[:, 1]
    return np.column_stack([f, f * K[:, 0], f * K[:, 6], f * K[:, 4], f * K[:, 9], D, np.abs(D), f * np.abs(D)])
def cv(A, y=None, reps=5, lam=30., tree=False, seed=0):
    y = d if y is None else y; out = np.zeros(n)
    for r in range(reps):
        fold = np.random.default_rng(seed + r).permutation(ng)[G] % 10
        for k in range(10):
            a, b = fold != k, fold == k
            if tree:
                from sklearn.ensemble import HistGradientBoostingRegressor as H
                out[b] += H(max_depth=3, learning_rate=.04, max_iter=120, min_samples_leaf=60, l2_regularization=10, random_state=r).fit(A[a], y[a]).predict(A[b])
            else:
                mu, sd = A[a].mean(0), A[a].std(0) + 1e-9; Z = (A[a] - mu) / sd; w = np.linalg.solve(Z.T @ Z + lam * np.eye(Z.shape[1]), Z.T @ (y[a] - y[a].mean())); out[b] += (A[b] - mu) / sd @ w + y[a].mean()
    return out / reps
def top(p, q): return (np.argsort(np.argsort(-p + 1e-9 * np.random.default_rng(1).random(n))) < q * n).astype(float)
def ci(z):
    z = np.where(np.isnan(z), 0, z); m = z.mean(); s = np.bincount(G, z - m, ng); se = math.sqrt((s @ s) * ng / (ng - 1)) / n; return m, m - 1.96 * se, m + 1.96 * se, se
f3 = lambda t: f'{t[0]:+.3f} [{t[1]:+.3f}, {t[2]:+.3f}]'
if __name__ == '__main__':
    print(n, 'positions', ng, 'games; move at 100k = 500k on', np.mean([mv[i][2] == mv[i][-1] for i in ids]).round(4))
    print('loss by nodes', dict(zip(CP, np.nanmean((np.array([best[i] for i in ids])[:, None] * 100 - traj), 0).round(3)))); print('gain 100k to 500k', f3(ci(d)), ' 100k to 200k', f3(ci(traj[:, 5] - traj[:, 2])))
    for q in (.2, .4, .6): print(f'send {q}: always-chance {q * d.mean():.3f}; stability first then chance {(d * (K[:, 0] == 0)).mean() + max(0, q - (K[:, 0] == 0).mean()) / K[:, 0].mean() * (d * K[:, 0]).mean():.3f}; K ridge {(d * top(cv(K), q)).mean():.3f}; perfect {np.sort(d)[::-1][:int(q * n)].sum() / n:.3f}')
    pk = cv(K); base = top(pk, .4); lossK = np.nanmean(np.where(base > 0, lossB, lossA)); print(f'loss K leaves at 40%: {lossK:.3f}; 10% of it: {lossK / 10:.3f}'); pt = cv(K, tree=True); print('K boosted trees at 40%', round((d * top(pt, .4)).mean(), 3))
    O = {'rd11': P['rd11.25000'], 'rd11-100': P['rd11.100000']}
    for o in ('rd10', 'rel512c', 'rel512c-100', 'lc0kb64', 'lc0kb64-100', 'own60kb64', 'wide', 'careful', 'hce', 'mcts'): O[o] = rd(o)
    own = list(O); O['noise'] = rd('noise'); O['PLANT stockfish'] = P['stockfish-19.25000']; O['PLANT gaia'] = P['gaia-4.5.2.25000']
    band = np.array([int(min(2, k[13] * 3)) * 5 + int(k[8] * 4.999) for k in K]); res = {}; F = {o: obs(O[o]) for o in O}; F['ALL OWN'] = np.hstack([F[o] for o in own]); F['ALL OUTSIDE'] = np.hstack([obs(P[e + '.25000']) for e in ('stockfish-19', 'gaia-4.5.2', 'triumviratus-9.0', 'incipit-0.7.0')])
    print('\nobserver | differs from main at 100k | gain if differs, if agrees | same, when main stable from 25k | S at 40% | S 20% | S 60% | S trees 40% | shuffled S')
    for o, A in F.items():
        pf = cv(np.hstack([K, A])); s = ci(d * (top(pf, .4) - base)); s2 = [ci(d * (top(pf, q) - top(pk, q))) for q in (.2, .6)]; tr = ci(d * (top(cv(np.hstack([K, A]), tree=True), .4) - top(pt, .4)))
        rng = np.random.default_rng(7); sh = []
        for _ in range(5):
            pm = np.arange(n)
            for b in np.unique(band): j = np.where(band == b)[0]; pm[j] = rng.permutation(j)
            B = np.hstack([obs(O[z], pm) for z in own]) if o == 'ALL OWN' else obs(O[o], pm) if o in O else None
            if B is None: break
            sh.append((d * (top(cv(np.hstack([K, B]), reps=2), .4) - top(cv(K, reps=2), .4))).mean())
        res[o] = s; fl = A[:, 0]; st = K[:, 0] == 1
        a = '' if o.startswith('ALL') else f'{fl.mean():.3f} | {d[fl == 1].mean():.3f}, {d[fl == 0].mean():.3f} | {d[(fl == 1) & st].mean():.3f}, {d[(fl == 0) & st].mean():.3f}'
        print(f'{o} | {a} | {f3(s)} | {f3(s2[0])} | {f3(s2[1])} | {f3(tr)} | {np.mean(sh) if sh else float("nan"):+.3f}', flush=True)
    from statistics import NormalDist
    pv = sorted((1 - NormalDist().cdf(res[o][0] / res[o][3]), o) for o in own); run = 0; print('\nHolm over the own observers:')
    for k, (p, o) in enumerate(pv): run = max(run, min(1, p * (len(pv) - k))); print(f'{o}: p {p:.4f}, Holm {run:.4f}', 'PASS' if run < .025 and res[o][0] >= .05 and res[o][0] > res['noise'][0] else '')
    for nm, pick in (('match', 'g'), ('Lc0', 't')):
        w = np.array([i[0] == pick for i in ids]); print(nm, {o: round((d * (top(cv(np.hstack([K, F[o]])), .4) - base))[w].mean(), 3) for o in F})
