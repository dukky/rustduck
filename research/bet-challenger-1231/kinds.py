"""kinds.py DIR THRESHOLDS.json: question 2. Cells of confirmed mistakes against those of rating games; useful yield; classifier on written concepts; share still made at 250,000 nodes."""
import sys, json, numpy as np, chess
from multiprocessing import Pool
from yields import S, val, J; from feats import feats
from sklearn.ensemble import HistGradientBoostingClassifier as H
from sklearn.model_selection import GroupKFold
from sklearn.metrics import roc_auc_score as auc
d = sys.argv[1]; TH = json.load(open(sys.argv[2])); rng = np.random.default_rng(2)
def cell(r): s = r['sig']; return int(np.digitize(s[9], [20, 36, 50]) * 6 + np.digitize(s[1], [.08, .22]) * 2 + (s[11] >= 3))
A = {n: S(f'{d}/{n}') for n in TH if n != 'low'}
def conf(s, t): return (s.p >= t) & s.dist & (np.nan_to_num(s.j) >= .05)
def hist(s, k, c=None): return np.bincount([cell(r) for r, q in zip(s.R, k) if q], None if c is None else c[s.g[k]], 24)
def ess(a, g): a = (a + .25) / (a.sum() + 6); g = g / g.sum(); return 1 / (g * g / a).sum()
G = A['G']; best = {}
for n, s in A.items():
    for t in TH[n]:
        k = conf(s, t); kg = conf(G, 0); T = s.terms(t); u = val(T.sum(1))[0] * ess(hist(s, k), hist(G, kg)); b = []
        for _ in range(1000):
            c = np.bincount(rng.integers(0, s.G, s.G), minlength=s.G); cg = np.bincount(rng.integers(0, G.G, G.G), minlength=G.G); b.append(val(T @ c)[0] * ess(hist(s, k, c), hist(G, kg, cg)))
        best[n, t] = (u, np.array(b)); print(f'{n} {t:.4f}: confirmed {k.sum()}, effective share after weighting to the games {ess(hist(s, k), hist(G, kg)):.2f}, useful yield {u:.3f} [{np.percentile(b, 2.5):.3f}, {np.percentile(b, 97.5):.3f}]')
for (n, t), (u, b) in best.items():
    if n[0] in 'CO':
        for (m, q), (u2, b2) in best.items():
            if m[0] in 'RG': print(f'useful {n} / {m} {q:.4f}: {u / u2:.2f} [{np.percentile(b / b2, 2.5):.2f}, {np.percentile(b / b2, 97.5):.2f}]')
with Pool(4) as P: X = {n: (lambda k: (P.map(feats, [r['fen'] for r, q in zip(s.R, k) if q], 20), s.g[k]))(conf(s, max(TH[n]))) for n, s in A.items()}
for n in A:
    if n == 'G': continue
    a, ga = X[n]; b, gb = X['G']; K = list(b[0]); Z = np.array([[f[q] for q in K] for f in a + b], float); y = np.r_[np.ones(len(a)), np.zeros(len(b))]; g = np.r_[ga, gb + 10 ** 6]; p = np.zeros(len(y))
    for i, j in GroupKFold(5).split(Z, y, g): p[j] = H(max_iter=100, max_leaf_nodes=8, learning_rate=.06).fit(Z[i], y[i]).predict_proba(Z[j])[:, 1]
    q = [auc(np.r_[np.ones(len(a)), np.zeros(len(b))][c], p[c]) for c in (rng.integers(0, len(y), len(y)) for _ in range(300))]; print(f'classifier {n} against G: area {auc(y, p):.3f} [{np.percentile(q, 2.5):.3f}, {np.percentile(q, 97.5):.3f}] ({len(a)} and {len(b)})')
    dz = sorted(((Z[y == 1].mean(0) - Z[y == 0].mean(0)) / (Z.std(0) + 1e-9)).tolist()); m = (Z[y == 1].mean(0) - Z[y == 0].mean(0)) / (Z.std(0) + 1e-9); o = np.argsort(-abs(m))[:8]; print('   ', ', '.join(f'{K[i]} {m[i]:+.2f}' for i in o))
for n, s in A.items(): k = conf(s, max(TH[n])); l = s.j250[k]; print(n, 'still made at 250,000 nodes: %.3f of %d' % (np.nanmean(l >= .05), k.sum()), 'mean es distance %.2f npm %.0f captures %.1f in check %.2f' % tuple(np.mean([[r['sig'][1], r['sig'][9], r['sig'][11], r['sig'][13]] for r, q in zip(s.R, k) if q], 0)))
