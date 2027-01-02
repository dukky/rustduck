"""The comparison of docs/disagreement-study-2027-01-02.md. fit.py NPZ VALUES(nets.py, pass) [seeds]"""
import sys, time
import numpy as np
from scipy.stats import norm
from sklearn.ensemble import HistGradientBoostingClassifier as HC, HistGradientBoostingRegressor as HR
from sklearn.metrics import roc_auc_score, log_loss
from rows import COLS
z = np.load(sys.argv[1]); r, nodes = z["r"], z["nodes"]; ev = np.loadtxt(sys.argv[2], dtype=np.int32)
SEEDS = int(sys.argv[3]) if len(sys.argv) > 3 else 1
assert len(ev) == len(r)
A = {c: r[:, i].astype(np.float32) for i, c in enumerate(["quiet", "game", "w"] + COLS)}
A["d"] = (ev[:, 1] - ev[:, 0]).astype(np.float32); A["flip"] = (ev[:, 2] + ev[:, 0]).astype(np.float32)
G = len(nodes); TOTAL = nodes.sum(); FOLD = np.random.default_rng(1).permutation(G) % 5; BOOT = np.random.default_rng(2).integers(0, G, (200, G))
MULT = np.stack([np.bincount(b, minlength=G) for b in BOOT]).astype(np.float32)
OWN = "depth ply beta se corr raw margin improving gain parent ttpv cut tb td ts tm hist idx stage less hung bestsee occ big clock".split()
ci = lambda v: f"{v[0]:+.2f} [{np.percentile(v[1:], 2.5):+.2f}, {np.percentile(v[1:], 97.5):+.2f}]"

def study(quiet):
    bad = (A["v0"] == -99999) | (A["v2"] == -99999) | (False if quiet else (A["v2"] < 0) & (A["others"] == -99999))
    use = (A["quiet"] == quiet) & ~bad & (True if quiet else (A["idx"] > 0))
    C = {k: v[use] for k, v in A.items()}; n = use.sum(); g = C["game"].astype(int); w = C["w"]; rng = np.random.default_rng(3)
    y = (C["v0"] > 0) & (C["v2"] > 0) if quiet else (C["v2"] < 0) & (C["others"] <= 0)
    rule = np.ones(n, bool) if quiet else C["se"] >= C["margin"]
    cost = np.maximum(C["n0"] - C["liven"], 0) if quiet else C["n0"]
    print(f"\n== {'late quiets' if quiet else 'reverse futility'}: {n} rows, {y.sum()} costly ({y[rule].sum()} where today's rule prunes), unknown {bad[A['quiet'] == quiet].sum()}")
    d = C["d"]
    band = (C["depth"] * 1000 + np.digitize(C["se"], [-250, -150, -100, -50, -25, 0, 25, 50, 100, 150, 250, 400]) * 50 + C["cut"] * 25 + np.digitize(C["occ"], [8, 14, 20, 26])).astype(int)
    o = np.argsort(band + rng.random(n) * .5, kind="stable"); o2 = np.argsort(band, kind="stable"); shuf = np.empty(n, np.float32); shuf[o2] = d[o]
    extra = lambda x: [x, np.abs(x), C["se"] + x]
    own = [C[k] for k in OWN]
    mean = [C[k] + d / 2 if k in ("se", "corr", "raw") else C[k] for k in OWN]
    arms = {"what the node knows": own, "+ difference of the two nets": own + extra(d), "control: differences shuffled": own + extra(shuf),
            "margins of the mean, no difference": mean, "margins of the mean + difference": mean + [d, np.abs(d)],
            "same net, other side to move": own + extra(C["flip"]),
            "+ absolute difference only": own + [np.abs(d)],
            "planted: answer blurred to d' 0.3": own + [(.3 * y + rng.standard_normal(n)).astype(np.float32)]}
    X0 = np.stack(own, 1); nh = np.ones(n)
    for f in range(5):
        t = np.flatnonzero(FOLD[g] != f); v = FOLD[g] == f
        nh[v] = HR(loss="poisson", max_iter=100, min_samples_leaf=300, early_stopping=False).fit(X0[t], cost[t] + 1).predict(X0[v])
    P = {}
    for name, x in arms.items():
        x = np.stack(x, 1); p = np.zeros(n)
        for f in range(5):
            t = np.flatnonzero(FOLD[g] != f); v = FOLD[g] == f
            for s in range(SEEDS):
                p[v] += HC(max_iter=250, learning_rate=.06, max_leaf_nodes=31, min_samples_leaf=200, early_stopping=False, random_state=s).fit(x[t], y[t]).predict_proba(x[v])[:, 1] / SEEDS
        P[name] = p; print("fitted", name, time.strftime("%X"), file=sys.stderr, flush=True)
    groups = [C["depth"] == 1, C["depth"] == 2, C["depth"] == 3, C["depth"] >= 4]
    M = np.vstack([np.ones(G, np.float32), MULT]); tot = M @ nodes
    levels = (.25, .5, .75) if quiet else (.5, 1, 2)
    def saved(p):
        """for each level, nodes saved, % of all, in each resample: reverse futility at level times today's errors; late quiets: minus the cost of undoing the prune until level of its errors are gone"""
        out = np.zeros((len(levels), len(M)))
        for m in groups:
            i = np.flatnonzero(m); i = i[np.argsort((p / nh)[i] * (-1 if quiet else 1), kind="stable")]
            if not len(i): continue
            e = (w * y)[i].astype(np.float32); c = (w * cost)[i].astype(np.float32); gi = g[i]; lr = rule[i]
            # Only rows with an error and the cost up to each of them matter: sums per step between errors, by game.
            at = np.flatnonzero(e); step = np.searchsorted(at, np.arange(len(i)), side="left"); ne = len(at)
            gc = [np.bincount(step[gi == h], c[gi == h], minlength=ne + 1) for h in range(G)]
            gc = np.stack(gc).astype(np.float32); ge = gi[at]; ea = e[at]; la = lr[at]
            for s in range(0, len(M), 20):
                cc = np.cumsum(M[s:s + 20] @ gc, 1, dtype=np.float64); ew = ea * M[s:s + 20][:, ge]; ce = np.cumsum(ew, 1, dtype=np.float64)
                for b in range(len(cc)):
                    full = ce[b, -1] if quiet else (ew[b] * la).sum(dtype=np.float64)
                    for j, l in enumerate(levels):
                        k = np.searchsorted(ce[b], l * full, side="left" if quiet else "right")
                        out[j, s + b] += (-1 if quiet else 1) * cc[b, min(k, ne)]
        return 100 * out / tot
    S = {k: saved(p) for k, p in P.items()}
    if not quiet:
        print("today's rule saves % of all nodes (nested counted again):", f"{100 * (w * cost)[rule].sum() / TOTAL:.1f}")
    b = P["what the node knows"]; near = rule
    for name, p in P.items():
        a = roc_auc_score(y, p); dp = lambda q: np.sqrt(2) * norm.ppf(roc_auc_score(y[near], q[near]))
        over = dp(p) ** 2 - dp(b) ** 2
        print(f"{name:38s} auc {a:.4f} loss {log_loss(y, np.clip(p, 1e-7, 1)):.5f} | where pruned today auc {roc_auc_score(y[near], p[near]):.4f}, d' over the first {np.sign(over) * abs(over) ** .5:+.2f} | level " +
              ", ".join(f"x{l}: {s[0]:.2f}%" for l, s in zip(levels, S[name])) + " | less the first: " + ", ".join(ci(s - q) for s, q in zip(S[name], S["what the node knows"])), flush=True)
    for a, bb in (("+ difference of the two nets", "control: differences shuffled"), ("margins of the mean + difference", "margins of the mean, no difference")):
        print(f"{a} LESS {bb}: " + ", ".join(ci(s - q) for s, q in zip(S[a], S[bb])))
    return S
study(False); study(True)
