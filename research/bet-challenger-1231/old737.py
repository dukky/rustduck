"""old737.py: the confirmed mistakes of each stream against the 737 judged mistakes at 250,000 nodes (bet-mistakes-1231; step 2 loss 2 hundredths or more after the wrong move): material classes and classifier"""
import json, csv, sys, numpy as np
sys.argv = ['kinds.py', 'm', 'th.json']
from yields import S; from feats import feats
from sklearn.ensemble import HistGradientBoostingClassifier as H
from sklearn.model_selection import GroupKFold
from sklearn.metrics import roc_auc_score as auc
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); es = lambda q: (sg(q[0][0] / 82) + sg(q[1][0] / 88)) / 2; F = {int(r['id']): r for r in csv.DictReader(open('mist/feats.csv'))}; PO = {int(l.split('\t')[0]): l.split('\t') for l in open('mist/pos.tsv')}
O = [r for a in range(4) for r in map(json.loads, open(f'mist/s2.{a}')) if r['big'] and es(r['j'][r['b']]) - es(r['j'][r['m']]) >= .02]; TH = json.load(open('th.json')); rng = np.random.default_rng(4)
cl = lambda n: np.round(np.bincount(np.digitize(n, [20, 36, 50]), minlength=4) / len(n), 2); print(len(O), 'old mistakes, by material', cl([int(F[r['id']]['npm']) for r in O]))
for n in ('G', 'Gp', 'R', 'Rp', 'C', 'C0'):
    s = S(f'm/{n}'); k = np.where((s.p >= max(TH[n])) & s.dist & (np.nan_to_num(s.j) >= .05))[0][:350]; a = [feats(s.R[i]['fen']) for i in k]; K = list(a[0]); Z = np.array([[float(f[q]) for q in K] for f in a] + [[float(F[r['id']][q]) for q in K] for r in O]); y = np.r_[np.ones(len(a)), np.zeros(len(O))]; g = np.r_[s.g[k], 10 ** 6 + np.unique([PO[r['id']][2] for r in O], return_inverse=True)[1]]; p = np.zeros(len(y))
    for i, j in GroupKFold(5).split(Z, y, g): p[j] = H(max_iter=100, max_leaf_nodes=8, learning_rate=.06, class_weight='balanced').fit(Z[i], y[i]).predict_proba(Z[j])[:, 1]
    q = [auc(y[c], p[c]) for c in (rng.integers(0, len(y), len(y)) for _ in range(300))]; print(n, len(a), 'by material', cl([f['npm'] for f in a]), 'classifier area %.3f [%.3f, %.3f]' % (auc(y, p), *np.percentile(q, [2.5, 97.5])))
