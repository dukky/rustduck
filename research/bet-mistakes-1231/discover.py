"""discover.py [plant]: groups proposed by the data, exploratory part only. Trees on what the cells leave of the squared error; how much of a fold set apart they explain; rules to found.json; clusters of the net's inner numbers."""
import sys
from load import *
from sklearn.ensemble import HistGradientBoostingRegressor as H
from sklearn.tree import DecisionTreeRegressor as D
from sklearn.model_selection import GroupKFold
S = ~held; sq = e ** 2; plant = len(sys.argv) > 1
if plant:
    f = (X[:, col['u_rim_knight']] + X[:, col['t_rim_knight']] > 0) & (X[:, col['locked_pawns']] >= 2); T = (w * sq).sum(); sq = sq + f * (.05 / .95 * T / (w * f).sum()); print('planted: rim knight and 2+ locked pawns, %.1f%% of turns, 5%% of the error' % (100 * (w * f).sum() / w.sum()))
r = sq - (np.bincount(cell, w * sq * S, 24) / np.maximum(np.bincount(cell, w * S, 24), 1e-9))[cell]; cap_ = np.quantile(r[S], .995); rc = np.minimum(r, cap_)
def cv(Y, mk, XX=X):
    j = np.where(S)[0]; p = np.zeros(len(Y))
    for a, b in GroupKFold(5).split(j, groups=opi[j]): p[j[b]] = mk().fit(XX[j[a]], Y[j[a]], sample_weight=w[j[a]]).predict(XX[j[b]])
    z = lambda q: 1 - q @ ((Y - p) ** 2) / (q @ (Y - np.average(Y[S], weights=w[S])) ** 2) if 0 else 1 - (q * (Y - p) ** 2).sum() / (q * (Y - np.average(Y[S], weights=w[S])) ** 2).sum()
    return 100 * z(w * S), boot(z, S, 400) * 100
mk = lambda: H(max_iter=120, learning_rate=.04, max_leaf_nodes=8, min_samples_leaf=60, l2_regularization=5)
if not plant:
    print('size of error, beyond the cells, explained out of fold: %.1f%% %s' % cv(rc, mk)); print('signed error explained out of fold (a value the net could simply add): %.1f%% %s' % cv(e, mk))
t = D(max_depth=3, min_samples_leaf=80).fit(X[S], rc[S], sample_weight=w[S]).tree_; R = []
def walk(n, rule):
    if t.children_left[n] < 0:
        z = np.all([(X[:, col[a]] > th) if s else (X[:, col[a]] <= th) for a, s, th in rule], 0) & S; R.append((excess(z, sq, w * S)[1], rule)); return
    a, th = NAMES[t.feature[n]], float(t.threshold[n]); walk(t.children_left[n], rule + [(a, 0, th)]); walk(t.children_right[n], rule + [(a, 1, th)])
walk(0, [])
# single features and pairs: the best splits by z
Q = []
for a in NAMES:
    x = X[:, col[a]]
    for th in np.unique(np.quantile(x[S], [.05, .1, .2, .5, .8, .9, .95])):
        for s in (0, 1):
            z = (x > th) if s else (x <= th); fr = (w * z * S).sum() / (w * S).sum()
            if .03 < fr < .6: g_ = np.bincount(opi[S], (w * rc * z)[S]); q = excess(z, sq, w * S)[1]; Q.append((g_.sum() / np.sqrt((g_ ** 2).sum()), q, [(a, s, float(th))]))
Q.sort(key=lambda q: -q[0]); print('single splits:'); print('\n'.join(f'  z {z:+.1f} excess {100 * q:+.1f}% {r_}' for z, q, r_ in Q[:14]))
top = [q[2][0] for q in Q[:30]]; P2 = []
for i in range(len(top)):
    for k in range(i):
        if top[i][0] == top[k][0]: continue
        z = np.all([(X[:, col[a]] > th) if s else (X[:, col[a]] <= th) for a, s, th in (top[i], top[k])], 0)
        if (z & S).sum() > 80: g_ = np.bincount(opi[S], (w * rc * z)[S]); P2.append((g_.sum() / np.sqrt((g_ ** 2).sum()), excess(z, sq, w * S)[1], [top[k], top[i]]))
P2.sort(key=lambda q: -q[0]); print('pairs:'); print('\n'.join(f'  z {z:+.1f} excess {100 * q:+.1f}% {r_}' for z, q, r_ in P2[:12])); print('tree leaves:'); print('\n'.join(f'  excess {100 * q:+.1f}% {r_}' for q, r_ in sorted(R, reverse=True, key=lambda q: q[0])[:4]))
if not plant:
    fd = [dict(name=' & '.join(f"{a}{'>' if s else '<='}{th:g}" for a, s, th in r_), rule=r_) for r_ in [q[2] for q in Q[:8]] + [q[2] for q in P2[:6]] + [r_ for _, r_ in sorted(R, reverse=True, key=lambda q: q[0])[:3]]]; json.dump(fd, open('found.json', 'w'))
