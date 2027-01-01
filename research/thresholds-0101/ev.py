"""ev.py H.bin NAME=OUT.f32 ...: nets on held-out positions of other games, judged by our own search of 8,000 nodes. First name = the net the others are compared with. 95% by game.
value: squared error (x1e4, expected score) after the best scale and shift; wrong: cost of answers on the wrong side of the real threshold (x100 a position), as the net stands and with a shift that keeps the number of cuts of the first net (fitted by kind).
The truth is recentred as in make.py (the mean of truth - corrected value within groups of value and pieces taken out). PLANT=1 or weak: made-up thresholds of make.py instead. MOVE=40: thresholds of reverse futility moved by so much (the margins of another policy).
The line `pairs` compares the later nets with the second one as well."""
import os, sys; from rd import *
a, v1, n = rd(sys.argv[1]); N = [x.split('=') for x in sys.argv[2:]]; O = {k: np.fromfile(f, np.float32).astype(float) for k, f in N}; base = N[0][0]
t = a['thr'].astype(float); c = a['corr'].astype(float); v = a['v2'].astype(float); g = np.unique(a['game'], return_inverse=True)[1]; ok = v > -32000; r = np.random.default_rng(0); W = r.multinomial(g.max() + 1, np.ones(g.max() + 1) / (g.max() + 1), 2000)
def ci(x, y, w):   # per cent less than the base
    p = np.bincount(g[w], x[w], g.max() + 1); q = np.bincount(g[w], y[w], g.max() + 1); b = 100 * (1 - (W @ p) / (W @ q)); return '%+5.1f [%+5.1f, %+5.1f]' % (100 * (1 - p.sum() / q.sum()), *np.percentile(b, [2.5, 97.5]))
def fit(f, w):
    X = np.c_[f[w], np.ones(w.sum())]; p = np.array([1., 0.])
    for _ in range(8): z = sg(X @ p); J = X * (z * (1 - z) / 400)[:, None]; p = p + np.linalg.lstsq(J, sg(v[w]) - z, rcond=None)[0]
    return p
f0 = a['raw'].astype(float)
if os.environ.get('PLANT'):
    nib = np.stack([a['nib'] & 15, a['nib'] >> 4], 2).reshape(len(a), 32); k = np.arange(32) < n[:, None]; has = lambda q: ((nib == 4 + 8 * q) & k).any(1); s_ = a['stm'].astype(int); near = has(0) * (s_ == 0) + has(1) * (s_ == 1) > 0
    d_ = np.where(near, r.normal(size=len(a)) * 30, 600. * r.choice([-1, 1], len(a))); c = 0 * c
    if os.environ['PLANT'] == 'weak': d_ = np.where((abs(d_) < 300) & (r.random(len(a)) < .55), 600. * r.choice([-1, 1], len(a)), d_)
    t = f0 + d_
t = t + float(os.environ.get('MOVE', 0)) * (a['kind'] > 0); u_ = np.where(ok, sg(v), 0)
q0 = a['noisy'] == 0; G = (np.searchsorted(np.quantile(f0[ok & q0], np.linspace(0, 1, 13)[1:-1]), f0) * 4 + np.minimum((n - 2) // 8, 3)) * 2 + ~q0; M = np.bincount(G[ok], (u_ - sg(f0 + c))[ok], 200) / np.maximum(np.bincount(G[ok], minlength=200), 1)
D = u_ - M[G] - sg(t); cost = lambda cut: 100 * abs(D) * (cut != (D >= 0))
B2 = list(O)[1] if len(O) > 1 else base
for nm, w in (('quiet, both', ok & (a['noisy'] == 0)), ('quiet stand pat', ok & (a['noisy'] == 0) & (a['kind'] == 0)), ('quiet reverse futility', ok & (a['noisy'] == 0) & (a['kind'] > 0)), ('with a sound capture', ok & (a['noisy'] == 1))):
    print(f'\n{nm}: {w.sum()} positions, {len(set(g[w]))} games'); E = {}
    for k, f in O.items():
        p = fit(f, w); e = 1e4 * (sg(f * p[0] + p[1]) - sg(v)) ** 2; raw = 1e4 * (sg(f) - sg(v)) ** 2; z = f + c - t; cut = z >= 0; eq = np.zeros(len(v), bool)
        for s in (a['kind'] == 0, a['kind'] > 0):
            u = w & s; 
            if u.sum(): m = int(((O[base] + c - t)[u] >= 0).sum()); eq[u] = z[u] >= np.sort(z[u])[-m] if m else False
        E[k] = raw, e, cost(cut), cost(eq); B = E[base]
        print(f'  {k:12s} scale {p[0]:.3f} shift {p[1]:+5.0f}  value as is {raw[w].mean():6.1f} less {ci(raw, B[0], w)}%  fitted {e[w].mean():6.1f} less {ci(e, B[1], w)}%  cuts {100 * cut[w].mean():.1f}%  wrong as is {E[k][2][w].mean():.3f} less {ci(E[k][2], B[2], w)}%  equal cuts {E[k][3][w].mean():.3f} less {ci(E[k][3], B[3], w)}%')
    for k in list(O)[2:]: print(f'  {k} against {B2}: value fitted less {ci(E[k][1], E[B2][1], w)}%; equal cuts less {ci(E[k][3], E[B2][3], w)}%; as is less {ci(E[k][2], E[B2][2], w)}%')
    for z in os.environ.get('POOL', '').split():      # POOL='T3+Tb/V2+Vb': the mean over seeds of one arm against another
        x, y_ = [[E[k] for k in side.split('+')] for side in z.split('/')]; A_ = [np.mean([e[j] for e in x], 0) for j in range(4)]; B_ = [np.mean([e[j] for e in y_], 0) for j in range(4)]
        print(f'  pooled {z}: value fitted less {ci(A_[1], B_[1], w)}%; equal cuts less {ci(A_[3], B_[3], w)}%; as is less {ci(A_[2], B_[2], w)}%')
