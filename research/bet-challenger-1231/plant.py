"""plant.py SET...: can the instrument learn? A planted error of +6 hundredths wherever the other side may still castle, added to labels, validation and test; how much of it each training set repairs. (The version inside teach.py ran out of memory.)"""
import sys, json, gc, numpy as np, chess
names = sys.argv[1:]; sys.argv = ['teach.py', 'm']
import teach as t
from teach import *
pl = lambda fen: .06 * bool(set(fen.split()[2]) & set('kq' if fen.split()[1] == 'w' else 'KQ'))
PO = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('mist/pos.tsv')}; J1 = {r['id']: r for a in range(4) for r in map(json.loads, open(f'mist/s1.{a}'))}
TT = [(q[2], q[9], J1[i], float(q[3])) for i, q in PO.items() if i in J1 and (int(q[2], 16) % 10 >= 6 or int(q[2], 16) % 10 < 2) and not chess.Board(q[9]).is_check()]; TT = [x for x in TT if quiet(x[1], x[2]['p'][1], x[2]['p'][0]) and quiet(x[1], x[2]['o'][1], x[2]['o'][0])]
Y = (lg([x[2]['p'][0] for x in TT], 82) + lg([x[2]['o'][0] for x in TT], 88)) / 2; W = np.array([x[3] for x in TT]); W = np.minimum(W, np.quantile(W, .99)); g = np.unique([x[0] for x in TT], return_inverse=True)[1]
GV = [(r['g'], r['fen'], r['v'], r['b']) for _, r in stream('G') if 'd' in r]; GV = [x for x in GV if quiet(x[1], x[3], x[2])]; vs = Set(GV); a = min(np.arange(.4, 1.3, .02), key=lambda a: np.var(vs.y - sgm(vs.v * a))); CAL[:] = [float(a), float((vs.y - sgm(vs.v * a)).mean())]; vs.r = vs.y - base(vs.v)
ts = Set([(x[0], x[1], 0, '') for x in TT]); rt = Y - base(ts.v); pt, pv = np.array([pl(x[1]) for x in TT]), np.array([pl(x[1]) for x in GV]); print('planted at %.1f%% of the test' % (100 * np.average(pt > 0, weights=W)))
for n in names:
    S = stream({'T': 'C', 'D': 'Rp'}[n[0]]); X = triples(S, 4016e6, n.endswith('A')); del S; gc.collect(); s = Set(X); p = np.array([pl(x[1]) for x in X]); out = []
    for add in (0, 1):
        V = ridge(s, s.r + add * p); ev = ((vs.r + add * pv)[:, None] - apply(vs, V)) ** 2; j = int(np.argmin(ev.mean(0))); out.append(apply(ts, [V[j]] * len(LAM))[:, 0])
    c = out[1]; e0, e1 = W * (rt + pt) ** 2, W * (rt + pt - c) ** 2; learned = out[1] - out[0]; b = [np.bincount(g, z) for z in (e0 - e1, e0)]; i = rng.integers(0, len(b[0]), (1000, len(b[0]))); q = np.percentile(100 * b[0][i].sum(1) / b[1][i].sum(1), [2.5, 97.5])
    print(f'{n}: {len(X)} positions, planted at {100 * (p > 0).mean():.1f}%; test error with the plant falls by {100 * (e0 - e1).sum() / e0.sum():.2f}% [{q[0]:.2f}, {q[1]:.2f}]; planted part learned: {100 * learned[pt > 0].mean():.2f} of 6 hundredths where planted, {100 * learned[pt == 0].mean():.2f} elsewhere', flush=True); del s, X; gc.collect()
