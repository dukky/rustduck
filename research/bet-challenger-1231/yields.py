"""yields.py DIR [plain|fix THRESHOLDS.json]: distinct confirmed mistakes per million nodes by stream and filter threshold; intervals by game. Without thresholds: a table over filters (pilot). With: the measured comparison."""
import sys, json, glob, os, numpy as np
from distinct import load
d = sys.argv[1]; TH = json.load(open(sys.argv[2])) if len(sys.argv) > 2 else None; J = {}
for f in glob.glob(d + '.j.*'):
    for r in map(json.loads, open(f)): J[r['f'], r['i']] = r
rng = np.random.default_rng(1)
class S:
    def __init__(s, f):
        s.n = os.path.basename(f).split('.')[0]; R = []; W = {}
        for x in sorted(glob.glob(f'{os.path.dirname(f)}/{s.n}.*')) or [f]:
            a, w = load(x); W.update(w); R += a
            for r in a: r['f'] = os.path.basename(x)
        s.R = R; G = {g: i for i, g in enumerate(dict.fromkeys([r['g'] for r in R] + list(W)))}; s.G = len(G); s.g = np.array([G[r['g']] for r in R]); s.w = np.zeros(s.G)
        for g, x in W.items(): s.w[G[g]] = x
        s.p = np.array([r['p'] for r in R]); s.s = np.array([r['s'] for r in R], float); s.c = np.array([r.get('n', 0) for r in R], float); s.has = np.array(['d' in r for r in R]); s.dist = np.array([bool(r.get('dist')) for r in R]); s.j = np.array([J.get((r['f'], r['i']), {}).get('l', np.nan) for r in R]); s.j250 = np.array([J.get((r['f'], r['i']), {}).get('l250', np.nan) for r in R])
    def terms(s, t, wt=None):
        """per game: distinct flagged, judged, confirmed, lasting, cost, checked"""
        k = s.p >= t; b = lambda x: np.bincount(s.g, x, s.G); D = s.dist & k; jd = D & ~np.isnan(s.j); cf = jd & (np.nan_to_num(s.j) >= .05); la = cf & (np.nan_to_num(s.j250) >= .05); lo = np.where(jd, np.nan_to_num(s.j), 0); return np.array([b(D), b(jd), b(cf), b(la), b(s.s + s.c * k) + s.w, b(k & s.has), b(lo)], float)
def val(T):
    """T: sums -> yields per million: confirmed, lasting, loss (points)"""
    with np.errstate(all='ignore'): return np.array([T[0] * T[2] / T[1], T[0] * T[3] / T[1], T[0] * T[6] / T[1]]) / (T[4] / 1e6)
def boot(T, n=2000): 
    G = T.shape[1]; out = np.zeros((n, 3))
    for i in range(n): c = np.bincount(rng.integers(0, G, G), minlength=G); out[i] = val(T @ c)
    return out
if __name__ == '__main__':
    A = [S(f'{d}/{n}') for n in sorted({os.path.basename(f).split('.')[0] for f in glob.glob(d + '/*')} - {'P', 'Pt'})]; B = {}
    for s in A:
        if not TH: ts = [0] + list(np.quantile(s.p, [.5, .7, .8, .9, .95, .98])) if s.p.max() > 0 else [0]
        else: ts = TH[s.n]
        for t in ts:
            T = s.terms(t); m = T.sum(1); v = val(m); b = boot(T, 2000 if TH else 300); q = np.percentile(b, [2.5, 97.5], axis=0); B[s.n, round(t, 5)] = (v, b)
            print(f'{s.n:6} filter {t:.4f} games {s.G} candidates {len(s.p)} checked {m[5]:.0f} flagged {m[0]:.0f} judged {m[1]:.0f} confirmed {m[2] / max(1, m[1]):.2f} lasting {m[3] / max(1, m[2]):.2f} | confirmed a M nodes {v[0]:.3f} [{q[0][0]:.3f}, {q[1][0]:.3f}] lasting {v[1]:.3f} loss {v[2]:.4f}')
    if TH:
        for c in [k for k in B if k[0][0] in 'CO']:
            for r in [k for k in B if k[0][0] in 'RG' or k[0] == 'C0' and c[0] != 'C0']:
                for i, n in ((0, 'confirmed'), (1, 'lasting'), (2, 'loss')): z = B[c][1][:, i] / B[r][1][:, i]; q = np.percentile(z, [2.5, 97.5]); print(f'{c} / {r} {n}: {B[c][0][i] / B[r][0][i]:.2f} [{q[0]:.2f}, {q[1]:.2f}]')
