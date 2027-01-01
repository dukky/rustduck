"""ev.py H.bin NAME=OUT.f32 ...: nets on held-out positions of other games, judged by our own search of 8,000 nodes. First name = the net the others are compared with. 95% by game.
value: squared error (x1e4, expected score) after the best scale and shift; wrong: cost of answers on the wrong side of the real threshold (x100 a position), as the net stands and with a shift that keeps the number of cuts of the first net (fitted by kind)."""
import sys; from rd import *
a, v1, n = rd(sys.argv[1]); N = [x.split('=') for x in sys.argv[2:]]; O = {k: np.fromfile(f, np.float32).astype(float) for k, f in N}; base = N[0][0]
t = a['thr'].astype(float); c = a['corr'].astype(float); v = a['v2'].astype(float); g = np.unique(a['game'], return_inverse=True)[1]; ok = v > -32000; r = np.random.default_rng(0); W = r.multinomial(g.max() + 1, np.ones(g.max() + 1) / (g.max() + 1), 2000)
def ci(x, y, w):   # per cent less than the base
    p = np.bincount(g[w], x[w], g.max() + 1); q = np.bincount(g[w], y[w], g.max() + 1); b = 100 * (1 - (W @ p) / (W @ q)); return '%+5.1f [%+5.1f, %+5.1f]' % (100 * (1 - p.sum() / q.sum()), *np.percentile(b, [2.5, 97.5]))
def fit(f, w):
    X = np.c_[f[w], np.ones(w.sum())]; p = np.array([1., 0.])
    for _ in range(8): z = sg(X @ p); J = X * (z * (1 - z) / 400)[:, None]; p = p + np.linalg.lstsq(J, sg(v[w]) - z, rcond=None)[0]
    return p
D = sg(v) - sg(t); cost = lambda cut: 100 * abs(D) * (cut != (D >= 0))
for nm, w in (('quiet, both', ok & (a['noisy'] == 0)), ('quiet stand pat', ok & (a['noisy'] == 0) & (a['kind'] == 0)), ('quiet reverse futility', ok & (a['noisy'] == 0) & (a['kind'] > 0)), ('with a sound capture', ok & (a['noisy'] == 1))):
    print(f'\n{nm}: {w.sum()} positions, {len(set(g[w]))} games'); E = {}
    for k, f in O.items():
        p = fit(f, w); e = 1e4 * (sg(f * p[0] + p[1]) - sg(v)) ** 2; raw = 1e4 * (sg(f) - sg(v)) ** 2; z = f + c - t; cut = z >= 0; eq = np.zeros(len(v), bool)
        for s in (a['kind'] == 0, a['kind'] > 0):
            u = w & s; 
            if u.sum(): m = int(((O[base] + c - t)[u] >= 0).sum()); eq[u] = z[u] >= np.sort(z[u])[-m] if m else False
        E[k] = raw, e, cost(cut), cost(eq); B = E[base]
        print(f'  {k:12s} scale {p[0]:.3f} shift {p[1]:+5.0f}  value as is {raw[w].mean():6.1f} less {ci(raw, B[0], w)}%  fitted {e[w].mean():6.1f} less {ci(e, B[1], w)}%  cuts {100 * cut[w].mean():.1f}%  wrong as is {E[k][2][w].mean():.3f} less {ci(E[k][2], B[2], w)}%  equal cuts {E[k][3][w].mean():.3f} less {ci(E[k][3], B[3], w)}%')
