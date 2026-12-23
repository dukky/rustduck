"""Positive control: the same engine at fewer nodes is a known loser (about 76 Elo per halving). power.py <labels+m dir>"""
import sys, json, glob, gzip, math, numpy as np
L = {}
for f in glob.glob(sys.argv[1] + '/**/label*.jsonl', recursive=True):
    for l in open(f): k, j, d = json.loads(l); L[k, j] = {m: (v[1][0] + v[1][1] / 2) / 1000 for m, v in d.items()}
names = {p['i']: p for p in json.load(open('scripts/diag/proxy/patches.json'))}
def at(it, n):
    r = it[0]
    for x in it:
        if x[2] <= n: r = x
    return r[4]
lim = [12500, 25000, 50000, 100000, 200000]; A = {n: {} for n in lim}; diff = {}; miss = [0, 0]; lab = {}
for f in glob.glob(sys.argv[1] + '/**/m-*.gz', recursive=True):
    for l in gzip.open(f, 'rt'):
        i, k, c, b = json.loads(l)
        for j in range(3):
            d = L[k, j]; t = max(d.values()); r = lambda m: t - d.get(m, min(d.values()))
            for n in lim: A[n].setdefault(k, []).append(r(at(b[j][2], n)))
            cm, bm = c[j][0], b[j][0]; miss[0] += cm not in d; miss[1] += bm not in d
            lab.setdefault(i, []).append((cm not in d) - (bm not in d)); diff.setdefault(i, {}).setdefault(k, []).append(r(cm) - r(bm))
print('unlabelled chosen moves: candidate %d base %d of %d' % (*miss, sum(len(v) for v in lab.values())))
ks = sorted(A[200000]); M = {n: np.array([np.mean(A[n][k]) for k in ks]) for n in lim}
for a, b in zip(lim, lim[1:]):
    d = M[a] - M[b]; print(f'{a}->{b}: regret {M[a].mean():.5f} -> {M[b].mean():.5f}, change {d.mean():.5f} +- {d.std()/len(d)**.5:.5f}')
h = (M[100000] - M[200000]).mean(); s = []
for i, x in sorted(diff.items(), key=lambda t: names[t[0]]['elo']):
    v = np.array([np.mean(a) for a in x.values()]); se = v.std() / len(v) ** .5; s.append(se)
    print(f"{names[i]['name']:24s} Elo {names[i]['elo']:+6.1f} regret {v.mean():+.5f} +- {se:.5f}  unlabelled {sum(lab[i]):+d}")
se = float(np.mean(s)); e = se / h * 76
print(f'one doubling = {h:.5f} regret = 76 Elo; patch se {se:.5f} = {e:.0f} Elo; for se 5 Elo need x{(e/5)**2:.0f} positions')
# The same control for score error (own calibration per node count), and CPU cost
S = {}; ms = {}
for f in glob.glob(sys.argv[1] + '/**/m-*.gz', recursive=True):
    for l in gzip.open(f, 'rt'):
        i, k, c, b = json.loads(l); ms[i] = ms.get(i, 0) + sum(p[1] for e in (c, b) for p in e)
        for j in range(3):
            for n in (100000, 200000):
                v = b[j][2][0][1]
                for x in b[j][2]:
                    if x[2] <= n: v = x[1]
                S.setdefault((i, n), []).append((k, v, max(L[k, j].values())))
D = {}
for (i, n), a in S.items():
    a = sorted(a); v = np.clip([x[1] for x in a], -3000, 3000) / 200; J = np.array([x[2] for x in a]); s = 1 / (1 + np.exp(-v))
    M = np.c_[np.ones(len(v)), s, np.tanh(v), v]; D[i, n] = np.abs(M @ np.linalg.lstsq(M, J, rcond=None)[0] - J)
d = np.mean([D[i, 100000] - D[i, 200000] for i in ms], 0); print(f'score error: one halving of nodes changes it by {d.mean():+.5f} +- {d.reshape(-1,3).mean(1).std()/(len(d)/3)**.5:.5f}')
print('CPU minutes per patch: mean %.1f, max %.1f' % (np.mean(list(ms.values())) / 6e4, max(ms.values()) / 6e4))
