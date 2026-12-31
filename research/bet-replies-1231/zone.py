"""zone.py <rows>: does touching the zone say anything beyond depth, rank and null score? Matched rates, and a fitted chooser with and without zone facts on held-out positions."""
import sys, numpy as np
X = np.loadtxt(sys.argv[1], dtype=np.int64)
pos, it, dep, idx, hist, se, ns, has, touch, exempt, chk, red, T, good, w = X.T
ok = (chk == 0); X = X[ok]; pos, it, dep, idx, hist, se, ns, has, touch, exempt, chk, red, T, good, w = X.T
w = w.astype(float); gain = se - ns; low = ns <= 0
thr = low & (gain >= 50)
print('rows', len(X), 'weighted share with null low', round((w*low).sum()/w.sum(), 3), 'threat', round((w*thr).sum()/w.sum(), 3))
g = np.random.default_rng(1); u, pi = np.unique(pos, return_inverse=True); W = g.multinomial(len(u), np.ones(len(u))/len(u), 400)
def cells(sel):
    db = np.digitize(dep, [5, 8]); ib = np.digitize(idx, [2, 4, 8, 16]); nb = np.digitize(-ns, [50, 100, 200, 400]); hb = np.digitize(hist, [-2000, 0, 4000]); return db*100 + ib*20 + nb*4 + hb
C = cells(None)
def matched(sel, off, ww):
    nC = C.max()+1
    a = np.bincount(C[sel & off], ww[sel & off], nC); ag = np.bincount(C[sel & off], (ww*good)[sel & off], nC)
    b = np.bincount(C[sel & ~off], ww[sel & ~off], nC); bg = np.bincount(C[sel & ~off], (ww*good)[sel & ~off], nC)
    k = (a > 0) & (b > 0); m = np.minimum(a, b)[k]; r1 = (ag[k]/a[k]*m).sum()/m.sum(); r2 = (bg[k]/b[k]*m).sum()/m.sum(); return r1, r2
for nm, bit in (('z1', 1), ('zl', 2), ('zt', 4), ('attacks something', 8)):
    for sn, sel in (('null low', low), ('threat', thr), ('threat, depth 5+', thr & (dep >= 5)), ('threat, static above alpha', thr & (se > 0))):
        off = touch & bit == 0; r = matched(sel, off, w); b = np.array([matched(sel, off, w*q[pi]) for q in W[:200]]); q = b[:, 0]/b[:, 1]
        print(f'{nm:18s} {sn:26s} off share {(w*(sel&off)).sum()/(w*sel).sum():.2f}  good: off {100*r[0]:.2f}% on {100*r[1]:.2f}%  ratio {r[0]/r[1]:.2f} [{np.percentile(q,2.5):.2f},{np.percentile(q,97.5):.2f}]')
# fitted chooser: throw away the moves least likely to be good; nodes saved against good moves lost
def feats(kind):
    f = [np.ones(len(X)), np.log(dep), np.log(idx), hist/8000, np.clip(se, -600, 600)/100, np.maximum(0, np.clip(-se, 0, 600))/100, red, exempt, np.log(dep)*np.log(idx)]
    if kind >= 1: f += [np.clip(ns, -600, 600)/100, np.clip(-ns, 0, 600)/100, np.clip(gain, 0, 400)/100, low, thr]
    if kind >= 2:
        for b in (1, 2, 4, 8): t = (touch & b > 0).astype(float); f += [t, t*thr, t*low, t*np.clip(gain, 0, 400)/100]
    if kind == 3: f += [np.where(g.random(len(X)) < .9, good, 1-good)]
    return np.stack([np.asarray(x, float) for x in f], 1)
def fit(F, y, w):
    mu, sd = F.mean(0), F.std(0)+1e-9; mu[0], sd[0] = 0, 1; F = (F-mu)/sd; b = np.zeros(F.shape[1])
    for _ in range(25):
        p = 1/(1+np.exp(-F@b)); H = (F*(w*p*(1-p))[:, None]).T@F + 1e-3*np.eye(len(b))*w.sum()/1e3; b += np.linalg.solve(H, F.T@(w*(y-p)) - 1e-6*w.sum()*b)
    return lambda G: ((G-mu)/sd)@b
half = pos % 2 == 0
for nm, k in (('engine signals', 0), ('+ null score', 1), ('+ zone', 2), ('+ planted 90%', 3)):
    F = feats(k); s = np.zeros(len(X))
    for a in (half, ~half): s[~a] = fit(F[a], good[a], w[a])(F[~a])
    p = 1/(1+np.exp(-s)); ll = -(w*(good*np.log(p)+(1-good)*np.log(1-p))).sum()/w.sum()
    o = np.argsort(s); cw = np.cumsum(w[o]*T[o]*(1-good[o]))/ (w*T).sum(); cg = np.cumsum(w[o]*good[o])/(w*good).sum()
    print(f'{nm:16s} log loss {ll:.5f}   good quiets lost when 25/50/75% of their nodes are skipped:', [f'{100*cg[np.searchsorted(cw, x)]:.1f}%' for x in (.25, .5, .75)])
