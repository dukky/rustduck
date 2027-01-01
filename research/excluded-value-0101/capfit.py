"""What the captures test adds to the forecast, in d' over the table. capfit.py LOG... (logs of log-captures.patch)"""
import sys, numpy as np
from sklearn.ensemble import HistGradientBoostingClassifier as H
from sklearn.metrics import roc_auc_score
from rows import COLS
from forecast_own import own
CC = ["asked", "surv", "survq", "qnodes", "best", "bestq", "bests"]; K = COLS[:35] + CC + COLS[35:39] + ["n4", "n8", "game"]
rows, nodes = [], []
for g, f in enumerate(sys.argv[1:]):
    n = 0
    for l in open(f):
        if l[0] == "P":
            t = l.split()
            if int(t[4]) >= 3: rows.append([int(x) for x in t[1:]] + [g])
        elif l[0] == "G": n += int(l.split()[2])
    nodes.append(n)
r = np.array(rows, dtype=np.int64); assert r.shape[1] == len(K), (r.shape, len(K)); C = {c: r[:, i] for i, c in enumerate(K)}
y = C["v2"] > 0; h = C["game"] % 2; n = len(y); rng = np.random.default_rng(5); N = sum(nodes)
print(f"games {len(nodes)} nodes {N} parents {n} = {n/N:.4f} a node; another wins {100*y.mean():.1f}%")
print(f"price a parent: net calls {(C['nmoves']-1).mean():.1f}, asked {C['asked'].mean():.2f}, quiescence nodes {C['qnodes'].mean():.1f}; a counted node: {(C['nmoves']-1).sum()/N:.2f} net calls, {C['qnodes'].sum()/N:.3f} quiescence nodes")
EDGE = [-400, -300, -200, -140, -100, -60, -30, 0, 30, 60, 100, 150, 250]
t = np.where(C["tb"] == 0, 0, np.where(C["tb"] == 3, 2, 1)); b = (((np.clip(C["depth"], 3, 11) - 3) * 2 + C["cut"]) * 3 + t) * 14 + np.searchsorted(EDGE, C["se"], side="left")
def table(m):
    p0 = y[m].mean(); a = np.bincount(b[m], minlength=756); k = np.bincount(b[m], y[m], 756); p = (k + 20 * p0) / (a + 20); return np.log(p / (1 - p))
def each(l): return np.logaddexp(0, np.where(y, -l, l))
base = np.zeros(n)
for i in (0, 1): base[h != i] = table(h == i)[b[h != i]]
z = rng.normal(size=n); s = np.where(y, 1, -1); G = np.arange(0, 6.01, .05); L = np.array([each(base + d * (s * d / 2 + z)).mean() for d in G])
def dp(x): return float(np.interp(-x, -L, G))
gb = np.stack([np.bincount(C["game"], minlength=len(nodes))] )[0]; bs = rng.integers(0, len(nodes), (400, len(nodes)))
def read(name, l, note=""):
    e = each(l); pg = np.bincount(C["game"], e, len(nodes)); v = [dp(pg[i].sum() / gb[i].sum() + L[0] - (np.bincount(C["game"], each(base), len(nodes))[i].sum() / gb[i].sum())) for i in bs]
    o = np.argsort(l); q = (1 / (1 + np.exp(-l))) < .0474
    print(f"{name:52s} loss {e.mean():.4f} d' {dp(e.mean()):.2f} [{np.quantile(v,.025):.2f}, {np.quantile(v,.975):.2f}] auc {roc_auc_score(y, l):.3f} says none under 4.7%: {100*q.mean():.0f}% of parents, {100*(q&y).sum()/y.sum():.1f}% of the winners lost {note}", flush=True)
def fit(f):
    x = np.stack([C[k] for k in f], 1).astype(np.float32); l = np.zeros(n)
    for i in (0, 1): l[h != i] = H(max_iter=200, learning_rate=.08, min_samples_leaf=200).fit(x[h == i], y[h == i]).decision_function(x[h != i])
    return l
read("table", base); read("all the node knows", fit(own)); read("+ best value of the net after another move", fit(own + ["best", "bestq", "asked"]))
read("+ captures test of every move", fit(own + CC)); read("captures test alone: does any survive, with the table's facts", fit(["depth", "cut", "se", "tb", "surv", "asked"]))
m = C["surv"] > 0; print(f"some move survives at {100*m.mean():.1f}% of parents; another wins there {100*y[m].mean():.1f}%, elsewhere {100*y[~m].mean():.1f}%")
for k in (0, 1):
    a = C["cut"] == k; print(f"  {'cut' if k else 'all'}: survives {100*m[a].mean():.1f}%, wins there {100*y[a&m].mean():.1f}%, elsewhere {100*y[a&~m].mean():.1f}%")
C["junk"] = rng.permutation(C["surv"]); read("control: survivors shuffled", fit(own + ["junk"]))
