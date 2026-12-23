"""fit.py <signals.json> [held]: ridge on the build half; with 'held', the single test on the other half."""
import json, sys
import numpy as np
from scipy.stats import spearmanr, rankdata
P = json.load(open('scripts/diag/proxy/patches.json')); R = {int(k): v for k, v in json.load(open(sys.argv[1])).items()}
F = ['regret', 'regret_time', 'serr', 'serr_time', 'depth_time', 'lognps', 'settle', 'changed']   # fixed before the pilot
P = [p for p in P if p['i'] in R]; B = [p for p in P if p['half'] == 'build']; H = [p for p in P if p['half'] == 'held']
val = lambda ps, n: np.array([R[p['i']]['s'][n][0] for p in ps])
E = lambda ps: np.array([p['elo'] for p in ps]); SE = lambda ps: np.array([p['se'] for p in ps])
rng = np.random.default_rng(1)
def boot(a, b, n=4000):
    r = []
    for _ in range(n):
        i = rng.integers(0, len(a), len(a)); r.append(spearmanr(a[i], b[i])[0])
    return np.nanpercentile(r, [2.5, 97.5])
def rel(ps): return max(.05, 1 - np.mean(SE(ps) ** 2) / np.var(E(ps), ddof=1))
def show(name, pred, ps):
    r = spearmanr(pred, E(ps))[0]; lo, hi = boot(np.asarray(pred), E(ps)); q = rel(ps) ** .5
    k = len(ps) // 3; drop = np.argsort(pred)[:k]; g = [ps[i]['name'] for i in drop if ps[i]['elo'] - 1.96 * ps[i]['se'] > 0]
    print(f'{name:14s} rho {r:+.2f} [{lo:+.2f},{hi:+.2f}] corrected {r/q:+.2f} [{lo/q:+.2f},{hi/q:+.2f}]  worst third holds {len(g)} gainers of {sum(p["elo"]-1.96*p["se"]>0 for p in ps)}')
def ridge(X, y, w, lam):
    m = np.average(X, axis=0, weights=w); s = X.std(0) + 1e-12; Z = (X - m) / s; c = np.average(y, weights=w); W = w / w.mean()
    b = np.linalg.solve((Z.T * W) @ Z + lam * np.eye(Z.shape[1]), (Z.T * W) @ (y - c)); return lambda A: c + (A - m) / s @ b, b
def model(names):
    X = np.c_[tuple(val(B, n) for n in names)]; y = np.clip(E(B), -20, 20); w = 1 / (SE(B) ** 2 + 25); best = None
    for lam in (1, 3, 10, 30, 100, 300):
        o = np.array([ridge(np.delete(X, i, 0), np.delete(y, i), np.delete(w, i), lam)[0](X[i:i+1])[0] for i in range(len(B))]); e = np.average((o - y) ** 2, weights=w)
        if best is None or e < best[0]: best = (e, lam, o)
    f, b = ridge(X, y, w, best[1]); m = np.average(y, weights=w); return f, b, best, np.average((y - m) ** 2, weights=w)
ALL = list(next(iter(R.values()))['s'])
if __name__ == '__main__':
    T = H if 'held' in sys.argv else B; print(len(B), 'build', len(H), 'held; Elo reliability', round(rel(T), 2))
    rl = {}
    for n in ALL:
        a = np.array([R[p['i']]['s'][n] for p in P if p['half'] == 'build' or T is H]); noise = np.mean(a[:, 1] ** 2) / max(1e-30, np.var(a[:, 0], ddof=1))
        print(f'{n:12s} mean sd {a[:,0].std():.5f} se {np.sqrt(np.mean(a[:,1]**2)):.5f} reliability {1-noise:+.2f} split-half r {np.corrcoef(a[:,2],a[:,3])[0,1]:+.2f}')
    for n in ALL: show(n, val(T, n) * (-1 if n in ('regret', 'regret_time', 'regret_25k', 'regret_lost', 'blunder', 'serr', 'serr_time', 'growth', 'settle', 'stable', 'hop', 'changed') else 1), T)
    if len(B) > 14:
        for nm, fs in (('MODEL', F), ('speed only', ['lognps']), ('depth only', ['depth'])):
            f, b, best, base = model(fs); print(nm, 'lambda', best[1], 'loo mse', round(best[0], 1), 'mean-only', round(base, 1), dict(zip(fs, np.round(b, 2))))
            if T is B: show(nm + ' loo', best[2], B)
            else:
                pr = f(np.c_[tuple(val(H, n) for n in fs)]); show(nm, pr, H); print('  rmse', round(float(np.sqrt(np.mean((pr - E(H)) ** 2))), 2), 'mean-only', round(float(np.sqrt(np.mean((np.average(E(B)) - E(H)) ** 2))), 2))
                if nm == 'MODEL': json.dump({p['name']: [float(x), p['elo'], p['se']] for x, p in zip(pr, H)}, open(sys.argv[1] + '.held', 'w'), indent=0)
