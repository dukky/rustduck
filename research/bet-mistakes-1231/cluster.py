"""cluster.py: 14 clusters of the net's 1,024 inner numbers (exploratory part fits, all are assigned) -> clusters.npy; what the inner numbers foretell of the error out of fold."""
import subprocess
from load import *
from sklearn.decomposition import PCA
from sklearn.cluster import KMeans
from sklearn.linear_model import RidgeCV
from sklearn.model_selection import GroupKFold
open('fens.txt', 'w').write('\n'.join(fen) + '\n')
o = subprocess.run(['./bin/acts'], input='acts fens.txt\nquit\n', capture_output=True, text=True).stdout.splitlines(); o = [l.split() for l in o if len(l) > 2000]; assert len(o) == len(fen), (len(o), len(fen))
A = np.array([np.frombuffer(bytes.fromhex(l[0]), np.uint8) for l in o], float); st = np.array([int(l[1]) for l in o], float); np.savez_compressed('acts.npz', a=A.astype(np.uint8), s=st)
S = ~held; Z = PCA(40, whiten=False, random_state=1).fit(A[S]); P = Z.transform(A); print('variance held by 40 axes %.2f' % Z.explained_variance_ratio_.sum())
c = KMeans(14, n_init=5, random_state=1).fit(P[S]).predict(P); np.save('clusters.npy', c)
for k in range(14): q = c == k; print(k, q.sum(), 'npm %.0f' % npm[q].mean(), 'sq err x1e4 %.0f' % (1e4 * np.average(e[q] ** 2, weights=w[q])))
j = np.where(S)[0]
for n, Y in (('signed error', e), ('squared error', np.minimum(e ** 2, np.quantile(e ** 2, .995)))):
    p = np.zeros(len(e))
    for a, b in GroupKFold(5).split(j, groups=opi[j]): p[j[b]] = RidgeCV(np.logspace(1, 7, 13)).fit(P[j[a]], Y[j[a]], sample_weight=w[j[a]]).predict(P[j[b]])
    print(n, 'from 40 axes, out of fold: %.1f%%' % (100 * (1 - (w * S * (Y - p) ** 2).sum() / (w * S * (Y - np.average(Y[S], weights=w[S])) ** 2).sum())))
