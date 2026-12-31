"""forecast.py fit FILES...: signs of a 5,000-node look -> chance that the check flags it. Logistic regression on the signs, their squares, logs and products; stored in forecast.npz. load() gives a function with .low (thresholds are chosen later, .low is where checking always happens)."""
import sys, json, numpy as np
def X(s):
    s = np.atleast_2d(np.asarray(s, float)); a = np.column_stack([s, np.abs(s[:, [2, 16]]), np.sqrt(np.abs(s[:, [2, 3, 16]])), np.log1p(s[:, [9, 11, 14]])]); return a
def P(z): return np.column_stack([z, z ** 2] + [z[:, i] * z[:, j] for i in range(z.shape[1]) for j in range(i)])
def load(path='forecast.npz'):
    import os
    if not os.path.exists(path): return None
    q = np.load(path); m, s, w, b = q['m'], q['s'], q['w'], float(q['b'])
    f = lambda v: float(1 / (1 + np.exp(-((P(np.clip((X(v) - m) / s, -5, 5)) @ w).item() + b)))); 
    class F:
        low = float(q['low'])
        def __call__(self, v): return f(v)
    return F()
def rows(fs): return [r for f in fs for r in map(json.loads, open(f)) if 'd' in r]
if __name__ == '__main__':
    from sklearn.linear_model import LogisticRegression
    from sklearn.ensemble import HistGradientBoostingClassifier as H
    from sklearn.metrics import roc_auc_score as auc
    from sklearn.model_selection import GroupKFold
    R = rows(sys.argv[1:]); S = np.array([r['sig'] for r in R]); y = np.array([r['d'] >= .05 for r in R]); g = np.array([r['g'].split('.')[0] + '.' + r['g'].split('.')[-1] if r['g'][0] in 'RCO' else r['g'] for r in R]); print(len(y), 'candidates', y.sum(), 'flagged')
    A = X(S); m, s = A.mean(0), A.std(0) + 1e-9; Z = P(np.clip((A - m) / s, -5, 5)); q = {}
    for C in (.0003, .001, .003, .01):
        p = np.zeros(len(y))
        for a, b in GroupKFold(5).split(Z, y, g): p[b] = LogisticRegression(C=C, max_iter=400).fit(Z[a], y[a]).predict_proba(Z[b])[:, 1]
        q[C] = auc(y, p); print('logistic', C, 'area %.4f' % q[C])
    p = np.zeros(len(y))
    for a, b in GroupKFold(5).split(S, y, g): p[b] = H(max_iter=150, learning_rate=.05, max_leaf_nodes=12, min_samples_leaf=40).fit(S[a], y[a]).predict_proba(S[b])[:, 1]
    print('trees area %.4f' % auc(y, p)); C = max(q, key=q.get); M = LogisticRegression(C=C, max_iter=1000).fit(Z, y); o = M.predict_proba(Z)[:, 1]
    np.savez('forecast.npz', m=m, s=s, w=M.coef_[0], b=M.intercept_[0], low=np.quantile(o, .7))
    for t in (.5, .7, .8, .9, .95): k = o >= np.quantile(o, t); print('top %.0f%%: flagged %.3f, holds %.2f of them' % (100 - 100 * t, y[k].mean(), y[k].sum() / y.sum()))
