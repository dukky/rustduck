"""Table of log odds "another move wins" (judge: +2) from depth, kind, margin and table entry -> src/excl_prior.rs; and the strength d' of
the full forecast over that table. prior.py NPZ OUT"""
import sys, numpy as np
import count as c
from sklearn.ensemble import HistGradientBoostingClassifier as H
C, D, y = c.C, c.D, ~c.V
EDGE = [-400, -300, -200, -140, -100, -60, -30, 0, 30, 60, 100, 150, 250]
def cell():
    m = np.searchsorted(EDGE, C["se"], side="left"); d = np.clip(C["depth"], 3, 11) - 3
    t = np.where(C["tb"] == 0, 0, np.where(C["tb"] == 3, 2, 1))
    return ((d * 2 + C["cut"]) * 3 + t) * 14 + m
N = 9 * 2 * 3 * 14; b = cell()
def table(mask):
    lo = np.zeros(N); p0 = y[mask].mean()
    n = np.bincount(b[mask], minlength=N); k = np.bincount(b[mask], y[mask], N); p = (k + 20 * p0) / (n + 20); return np.log(p / (1 - p))
def loss(l, yy): return np.mean(np.logaddexp(0, np.where(yy, -l, l)))
t = table(D)
open(sys.argv[2], "w").write("// Fitted by research/excluded-value-0101/prior.py.\npub(super) const PRIOR: [i16; %d] = [\n" % N + "".join("    " + ", ".join(str(int(round(100 * v))) for v in t[i:i + 14]) + ",\n" for i in range(0, N, 14)) + "];\n")
I = np.flatnonzero(D); half = C["game"] % 2; l = np.zeros(len(D)); g = np.zeros(len(D)); rng = np.random.default_rng(5)
import forecast_own as fo
x = np.stack([C[k] for k in fo.own], 1).astype(np.float32)
for h in (0, 1):
    a = D & (half == h); v = D & (half != h); l[v] = table(a)[b[v]]
    i = np.flatnonzero(a); i = rng.choice(i, min(len(i), 800000), False)
    g[v] = H(max_iter=200, learning_rate=.08, min_samples_leaf=200).fit(x[i], y[i]).decision_function(x[v])
yy = y[I]; z = rng.normal(size=len(I)); s = np.where(yy, 1, -1)
print("log loss: table %.4f, full forecast %.4f" % (loss(l[I], yy), loss(g[I], yy)))
for d in (.5, .75, 1, 1.25, 1.5, 2, 3): print("  table + d' %.2f: %.4f" % (d, loss(l[I] + d * (s * d / 2 + z), yy)))
