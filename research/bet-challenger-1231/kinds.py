"""kinds.py DIR THRESHOLDS.json: question 2. Cells of confirmed mistakes against those of rating games; useful yield; classifier on written concepts; share still made at 250,000 nodes."""
import sys, json, numpy as np, chess
from multiprocessing import Pool
from yields import S, val, J; from feats import feats
from sklearn.ensemble import HistGradientBoostingClassifier as H
from sklearn.model_selection import GroupKFold
from sklearn.metrics import roc_auc_score as auc
d = sys.argv[1]; TH = json.load(open(sys.argv[2])); rng = np.random.default_rng(2)
def cell(r): s = r['sig']; return int(np.digitize(s[9], [20, 36, 50]) * 6 + np.digitize(s[1], [.08, .22]) * 2 + (s[11] >= 3))
A = {n: S(f'{d}/{n}') for n in TH if n != "low"}
def conf(s, t): return (s.p >= t) & s.dist & (np.nan_to_num(s.j) >= .05)
def hist(s, k, c=None): return np.bincount([cell(r) for r, q in zip(s.R, k) if q], None if c is None else c[s.g[k]], 24)
def ess(a, g): a = (a + .25) / (a.sum() + 6); g = g / g.sum(); return 1 / (g * g / a).sum()
G = A['G']
import multiprocessing as mp
with mp.get_context('fork').Pool(3) as P: X = {n: (lambda k: (P.map(feats, [r['fen'] for r, q in zip(s.R, k) if q], 20), s.g[k]))(conf(s, max(TH[n]))) for n, s in A.items()}
for n in A:
    if n == 'G': continue
    a, ga = X[n]; b, gb = X['G']; K = list(b[0]); Z = np.array([[f[q] for q in K] for f in a + b], float); y = np.r_[np.ones(len(a)), np.zeros(len(b))]; g = np.r_[ga, gb + 10 ** 6]; p = np.zeros(len(y))
    for i, j in GroupKFold(5).split(Z, y, g): p[j] = H(max_iter=100, max_leaf_nodes=8, learning_rate=.06).fit(Z[i], y[i]).predict_proba(Z[j])[:, 1]
    q = [auc(np.r_[np.ones(len(a)), np.zeros(len(b))][c], p[c]) for c in (rng.integers(0, len(y), len(y)) for _ in range(300))]; print(f'classifier {n} against G: area {auc(y, p):.3f} [{np.percentile(q, 2.5):.3f}, {np.percentile(q, 97.5):.3f}] ({len(a)} and {len(b)})')
    dz = sorted(((Z[y == 1].mean(0) - Z[y == 0].mean(0)) / (Z.std(0) + 1e-9)).tolist()); m = (Z[y == 1].mean(0) - Z[y == 0].mean(0)) / (Z.std(0) + 1e-9); o = np.argsort(-abs(m))[:8]; print('   ', ', '.join(f'{K[i]} {m[i]:+.2f}' for i in o))
for n, s in A.items(): k = conf(s, max(TH[n])); l = s.j250[k]; print(n, 'still made at 250,000 nodes: %.3f of %d' % (np.nanmean(l >= .05), k.sum()), 'mean es distance %.2f npm %.0f captures %.1f in check %.2f' % tuple(np.mean([[r['sig'][1], r['sig'][9], r['sig'][11], r['sig'][13]] for r, q in zip(s.R, k) if q], 0)))

# phases, coarse useful share (four material classes only), and free steering: every candidate charged 5,000 nodes
ph = lambda s, k: np.bincount([int(np.digitize(r['sig'][9], [20, 36, 50])) for r, q in zip(s.R, k) if q], minlength=4)
hg = ph(G, conf(G, 0)) + 0.
for n, s in A.items():
    t = max(TH[n]); h = ph(s, conf(s, t)) + 0.; T = s.terms(t).sum(1); y = val(T)[0]; T2 = T.copy(); T2[4] = 5000 * len(s.p) + (s.c * (s.p >= t)).sum(); a, g = h / h.sum(), hg / hg.sum(); print(n, 'by material 0-20, 20-36, 36-50, 50+:', np.round(a, 3), 'yield %.3f' % y, 'useful by material %.3f' % (y / (g * g / np.maximum(a, 1e-3)).sum()), 'if steering were free %.3f' % val(T2)[0], 'mean forecast %.3f, over the filter %.3f' % (s.p.mean(), (s.p >= t).mean()), 'own cost a candidate %.0f' % ((s.s.sum() + s.w.sum()) / len(s.p)))
r = A['R']; T = r.terms(0); z = []
for i in range(200): q = rng.permutation(r.G); a, b = val(T[:, q[::2]].sum(1))[0], val(T[:, q[1::2]].sum(1))[0]; z.append(a / b)
print('halves of R: first split %.2f, 95%% of splits %.2f to %.2f' % (z[0], *np.percentile(z, [2.5, 97.5])))
for n in ('C', 'Rp'):
    s = A[n]; print(n, 'flagged share by forecast fifth', [round(float(np.mean([r['d'] >= .05 for r in s.R if 'd' in r and lo <= r['p'] < hi])), 3) for lo, hi in ((.17, .2), (.2, .25), (.25, .3), (.3, .4), (.4, 1))])
