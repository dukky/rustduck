"""Step 1, F. forecast.py NPZ: how much of the saving is left for a forecast that may be wrong. Fitted on half the games, read on the other."""
import sys, numpy as np
import count as c
from sklearn.ensemble import HistGradientBoostingClassifier as H
from sklearn.metrics import roc_auc_score, log_loss
C, D, V, low = c.C, c.D, c.V, c.low
own = "depth ply cut stage first se corr hist cont improving ttpv ext sing tb td ts nmoves caps bestsee besthist hung occ nullprev clock".split()
def X(f): return np.stack([C[k] for k in f], 1).astype(np.float32)
half = C["game"] % 2; rng = np.random.default_rng(3); I = np.flatnonzero(D)
def fit(f, y, shuffle=False):
    p = np.ones(len(D)); x = X(f)
    for h in (0, 1):
        t = I[half[I] == h]; v = I[half[I] != h]
        if len(t) > 800000: t = rng.choice(t, 800000, False)
        yy = y[t]; yy = rng.permutation(yy) if shuffle else yy
        m = H(max_iter=200, learning_rate=.08, max_leaf_nodes=31, min_samples_leaf=200).fit(x[t], yy); p[v] = m.predict_proba(x[v])[:, 1]
    return p
def read(name, p, y):
    a = roc_auc_score(y[I], p[I]); L = log_loss(y[I], np.clip(p[I], 1e-6, 1)); b = y[I].mean(); L0 = -(b * np.log(b) + (1 - b) * np.log(1 - b))
    out = f"{name:44s} auc {a:.3f} loss {L:.4f} of {L0:.4f} |"
    wins = np.sort(p[D & ~low])
    for q in (.01, .02, .05, .1):
        t = wins[int(q * len(wins))]; s = D & (p < t)
        out += f" lose {100*q:.0f}%: skip {100*s[D].mean():.0f}% of parents, {c.ci(c.union(s), c.nodes)}"
        if q == .02:
            sv = s & ~V; out += f" (verified winners lost {100*sv.sum()/(D&~V).sum():.1f}%)"
    print(out, flush=True)
live = ~low; ver = ~V
n = len(D)
p = fit(own, live); read("all the node knows, aim: live winner", p, live); best = p
read("same forecast read on verified winners", p, ver)
p2 = fit(own, ver); read("all the node knows, aim: verified winner", p2, ver)
read("without the first failure", fit([k for k in own if k not in ("first", "hist", "cont", "ext", "sing")], live), live)
read("depth, kind and margin only", fit(["depth", "cut", "se"], live), live)
read("only how far the first move failed", fit(["first"], live), live)
read("+ free: excluded search +0 (score)", fit(own + ["v0"], live), live)
read("+ free: excluded search +2 (score)", fit(own + ["v2"], live), live)
print("controls"); read("fitted to shuffled answers", fit(own, live, True), live); read("random choice", rng.random(n), live)
print("where the saving of the forecast at 2% sits")
t = np.sort(best[D & live])[int(.02 * (D & live).sum())]; s = D & (best < t)
for nm, m in [(f"depth {a}-{b}", (C["depth"] >= a) & (C["depth"] <= b)) for a, b in ((3, 4), (5, 6), (7, 8), (9, 99))] + [("expected cut", C["cut"] == 1), ("expected all", C["cut"] == 0)]:
    print(f"  {nm:14s} skipped {100*s[D&m].mean():.0f}% alone {c.ci(c.union(s & m), c.nodes)}")
