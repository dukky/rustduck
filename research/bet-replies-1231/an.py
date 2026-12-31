"""an.py <run dir> <depths> <deep run?>: coverage tables, 95% bootstrap by position."""
import sys, os, numpy as np
D, deps, pre = sys.argv[1], [int(x) for x in sys.argv[2].split(',')], sys.argv[3]
V = {1: 'known', 2: 'first', 3: 'seq', 4: 'seq+known', 5: 'wrong', 6: 'self', 9: 'zones'}
R = ["all", "null", "z1", "zl", "zt", "zl_quiet", "threat", "threat_zl", "threat_zt_quiet", "coin", "rank4", "rank8", "planted", "threat_z1"]
g = np.random.default_rng(1)
T = {}
for v in V:
    f = f'{D}/{pre}{v}'
    if not os.path.exists(f): continue
    for l in open(f):
        a = l.rstrip('\n').split('\t'); T[v, int(a[0]), int(a[2])] = (int(a[3]), int(a[4]), [np.array(list(map(int, x.split(',')))) for x in a[5:]])
vs = sorted({k[0] for k in T})
main = [v for v in vs if v != 6]
P = sorted(set.intersection(*[{k[1] for k in T if k[0] == v and k[2] == max(deps)} for v in main]))
print(len(P), 'positions reach', max(deps))
bad = sum(T[v, p, d][0] != T[main[0], p, d][0] for v in main for p in P for d in deps); print('node counts that differ between runs:', bad)
W = g.multinomial(len(P), np.ones(len(P)) / len(P), 2000)
def ci(num, den):
    b = (W @ num) / (W @ den); return f'{100*num.sum()/den.sum():6.1f} [{100*np.percentile(b,2.5):5.1f},{100*np.percentile(b,97.5):5.1f}]'
for d in deps:
    print(f'\ndepth {d}, mean nodes', int(np.mean([T[main[0], p, d][0] for p in P])))
    n = np.array([T[main[0], p, d][0] for p in P], float); base = None
    for v in vs:
        if v in (6, 9): continue
        c = np.array([T[v, p, d][2][3].sum() for p in P], float); q = np.array([T[v, p, d][1] for p in P], float)
        s = np.array([T[v, p, d][2][1].sum() for p in P]); f = np.array([T[v, p, d][2][2].sum() for p in P]); t = np.array([T[v, p, d][2][0].sum() for p in P])
        if v == 1: base = c
        by = np.array([T[v, p, d][2][3] for p in P]).sum(0) / n.sum() * 100
        print(f'{V[v]:10s} covered {ci(c, n)}  over known {ci(c-base, n) if base is not None else ""}  paid {ci(c-q, n)}  false {100*f.sum()/s.sum():.3f}%  tried {t.sum()} ok {100*s.sum()/t.sum():.1f}%  by child depth 1,2,3-4,5-7,8+: {np.round(by,1)}')
    if 9 in vs:
        A = np.array([[T[9, p, d][2][k] for k in (6, 7, 8, 9)] for p in P], float)
        allg = A[:, 2].sum(0); 
        for k in range(14):
            N = A[:, 1, k]; G = A[:, 2, k]
            print(f'  {R[k]:16s} perfect use {ci(A[:,0,k], n)}  moves {100*N.sum()/A[:,1,0].sum():5.1f}%  good {ci(G, N)}  of all good quiets {100*G.sum()/A[:,2,0].sum():5.1f}%')
        print('  free null cost', ci(np.array([T[9, p, d][1] for p in P], float), n))
for d in sorted({k[2] for k in T if k[0] == 6}):
    if d < 8: continue
    X = [T[k][2] for k in T if k[0] == 6 and k[2] == d]
    print('self, depth', d, 'by calls', round(100*sum(x[1].sum() for x in X)/sum(x[5].sum() for x in X), 1), 'by bucket', np.round(100*sum(x[1] for x in X)/np.maximum(1, sum(x[5] for x in X)), 1), 'by nodes', round(100*sum(x[3].sum() for x in X)/sum(x[4].sum() for x in X), 1))
