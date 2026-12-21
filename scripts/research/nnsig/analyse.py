#!/usr/bin/env python3
"""A2 gate (ideas program, 21 Dec): do signals the NNUE already computes predict
its own static-eval error better than the cheap features of the 6 Nov study?

Input: CSV from the engine's `nnsig` command (branch ideas-a2-continue-nnsig).
Error: t = |sigmoid(score/400) - sigmoid(eval/400)| (WDL space), tcp = |score - eval|,
both in net units (val-g19 scores are net scale; eval = raw net output).
"Large": t > 0.0622 (= 100 cp at equality). Every model is fitted on the even
rows and scored on the odd rows. Gate: Spearman >= 0.45, or AUC >= cells + 0.03.

    python3 -I analyse.py g19.csv [--mul 1.0] [--boot 200]
"""
import csv
import math
import random
import sys

LARGE_T = 1 / (1 + math.exp(-0.25)) - 0.5


def sig(x):
    return 1 / (1 + math.exp(-x / 400))


def ranks(xs):
    order = sorted(range(len(xs)), key=xs.__getitem__)
    r = [0.0] * len(xs)
    i = 0
    n = len(order)
    while i < n:
        j = i
        v = xs[order[i]]
        while j + 1 < n and xs[order[j + 1]] == v:
            j += 1
        avg = (i + j) / 2
        for k in range(i, j + 1):
            r[order[k]] = avg
        i = j + 1
    return r


def pearson(a, b):
    n = len(a)
    ma, mb = sum(a) / n, sum(b) / n
    cov = va = vb = 0.0
    for x, y in zip(a, b):
        dx, dy = x - ma, y - mb
        cov += dx * dy
        va += dx * dx
        vb += dy * dy
    return cov / math.sqrt(va * vb) if va > 0 and vb > 0 else float("nan")


def auc(pr, labels):
    pos = sum(labels)
    neg = len(labels) - pos
    s = sum(r for r, l in zip(pr, labels) if l)
    return (s - pos * (pos - 1) / 2) / (pos * neg)


def top_capture(pred, labels, frac=0.1, seed=1):
    rnd = random.Random(seed)
    keyed = sorted(range(len(pred)), key=lambda i: (pred[i], rnd.random()), reverse=True)
    k = int(len(pred) * frac)
    return sum(labels[i] for i in keyed[:k]) / sum(labels)


def bin_of(x, edges):
    for i, e in enumerate(edges):
        if x < e:
            return i
    return len(edges)


def quantile_edges(vals, q):
    s = sorted(vals)
    return [s[len(s) * k // q] for k in range(1, q)]


def load(path, mul):
    rows = []
    with open(path) as f:
        for r in csv.DictReader(f):
            d = {k: float(v) for k, v in r.items()}
            e = d["eval"] * mul
            s = d["score"]
            d["eval"] = e
            d["t"] = abs(sig(s) - sig(e))
            d["tcp"] = min(abs(s - e), 2000.0)
            rows.append(d)
    return rows


SIGNALS = {
    # sparse input / accumulator
    "nnz chunks (sum)": lambda r: r["nnzc_us"] + r["nnzc_them"],
    "nnz bytes (sum)": lambda r: r["nnzb_us"] + r["nnzb_them"],
    "pairwise x sum": lambda r: r["xsum_us"] + r["xsum_them"],
    "acc mean (clamped)": lambda r: r["accmean_us"] + r["accmean_them"],
    "acc saturated": lambda r: r["accsat_us"] + r["accsat_them"],
    "acc zero lanes": lambda r: r["acczero_us"] + r["acczero_them"],
    "acc |mean|": lambda r: r["accabs_us"] + r["accabs_them"],
    "acc mean us-them": lambda r: abs(r["accmean_us"] - r["accmean_them"]),
    # head internals
    "|head cp|": lambda r: abs(r["head_cp"]),
    "head opposes linear": lambda r: min(abs(r["head_cp"]), abs(r["lin_cp"])) if r["head_cp"] * r["lin_cp"] < 0 else 0.0,
    "z1 active": lambda r: r["z1act"],
    "z1 saturated": lambda r: r["z1sat"],
    "z1 dead": lambda r: r["z1dead"],
    "z1 near edge": lambda r: r["z1edge"],
    "z1 std": lambda r: r["z1std"],
    "z2 active": lambda r: r["z2act"],
    "z2 near edge": lambda r: r["z2edge"],
    # output-bucket and expert disagreement
    "bucket |prev-cur|": lambda r: r["bk_prev"],
    "bucket |next-cur|": lambda r: r["bk_next"],
    "bucket std (all 8)": lambda r: r["bk_std"],
    "bucket range (nbrs)": lambda r: r["bk_range"],
    "expert max |diff|": lambda r: r["exp_maxdiff"],
    "expert mean |diff|": lambda r: r["exp_meandiff"],
}
# Signals available from one ordinary evaluation (no extra bucket/expert evals).
FREE = [k for k in SIGNALS if not k.startswith("bucket") and not k.startswith("expert")]

CHEAP = {
    "-|eval|": lambda r: -abs(r["eval"]),
    "pieces": lambda r: r["pieces"],
    "en prise (both)": lambda r: r["enprise_us"] + r["enprise_them"],
    "|material-eval|": lambda r: abs(r["material"] * 100 - r["eval"]),
}


def cell(r):
    return (
        bin_of(abs(r["eval"]), [25, 50, 100, 150, 200, 300, 500, 800]),
        int(r["pieces"]) // 4,
        min(int(r["enprise_us"]), 2),
        min(int(r["enprise_them"]), 2),
        bin_of(abs(r["material"] * 100 - r["eval"]), [50, 100, 200, 400]),
    )


def cell_model(fit_rows, key, target="t", shrink=50):
    sums = {}
    for r in fit_rows:
        a = sums.setdefault(key(r), [0.0, 0])
        a[0] += r[target]
        a[1] += 1
    glob = sum(r[target] for r in fit_rows) / len(fit_rows)
    m = {c: (s + shrink * glob) / (n + shrink) for c, (s, n) in sums.items()}
    return lambda r: m.get(key(r), glob)


def solve(a, b):
    n = len(b)
    m = [row[:] + [b[i]] for i, row in enumerate(a)]
    for c in range(n):
        p = max(range(c, n), key=lambda i: abs(m[i][c]))
        m[c], m[p] = m[p], m[c]
        if abs(m[c][c]) < 1e-12:
            continue
        for i in range(n):
            if i != c:
                f = m[i][c] / m[c][c]
                for j in range(c, n + 1):
                    m[i][j] -= f * m[c][j]
    return [m[i][n] / m[i][i] if abs(m[i][i]) > 1e-12 else 0.0 for i in range(n)]


def ols(xs, y, ridge=1e-3):
    """xs: list of feature columns. Returns weights incl. intercept (last)."""
    k = len(xs) + 1
    cols = xs + [[1.0] * len(y)]
    a = [[sum(p * q for p, q in zip(cols[i], cols[j])) for j in range(k)] for i in range(k)]
    n = len(y)
    for i in range(k - 1):
        a[i][i] += ridge * n
    b = [sum(p * q for p, q in zip(cols[i], y)) for i in range(k)]
    return solve(a, b)


class Std:
    def __init__(self, vals):
        self.m = sum(vals) / len(vals)
        self.s = math.sqrt(sum((v - self.m) ** 2 for v in vals) / len(vals)) or 1.0

    def __call__(self, v):
        return (v - self.m) / self.s


def linear_model(fit, feats, target="t"):
    cols = []
    stds = []
    for f in feats:
        v = [f(r) for r in fit]
        s = Std(v)
        stds.append(s)
        cols.append([s(x) for x in v])
    w = ols(cols, [r[target] for r in fit])
    return lambda r: sum(wi * s(f(r)) for wi, s, f in zip(w, stds, feats)) + w[-1], w


def binned(fit, f, q=20, target="t"):
    """Additive-model encoding of one feature: its quantile-bin mean target (fit rows)."""
    vals = [f(r) for r in fit]
    edges = sorted(set(quantile_edges(vals, q)))
    sums = [[0.0, 0] for _ in range(len(edges) + 1)]
    for v, r in zip(vals, fit):
        b = bin_of(v, edges)
        sums[b][0] += r[target]
        sums[b][1] += 1
    glob = sum(r[target] for r in fit) / len(fit)
    means = [(s + 20 * glob) / (n + 20) for s, n in sums]
    return lambda r: means[bin_of(f(r), edges)]


CHEAP_GAM = {
    "|eval|": lambda r: abs(r["eval"]),
    "pieces": lambda r: r["pieces"],
    "ep_us": lambda r: r["enprise_us"],
    "ep_them": lambda r: r["enprise_them"],
    "att": lambda r: r["attacked_us"] + r["attacked_them"],
    "|material-eval|": lambda r: abs(r["material"] * 100 - r["eval"]),
}


def main():
    args = sys.argv[1:]
    mul, boot = 1.0, 0
    paths = []
    while args:
        a = args.pop(0)
        if a == "--mul":
            mul = float(args.pop(0))
        elif a == "--boot":
            boot = int(args.pop(0))
        else:
            paths.append(a)
    rows = load(paths[0], mul)
    n = len(rows)
    print(f"{paths[0]}: {n} positions, eval = {mul} x net output")
    # scale check: mean t at a few multipliers
    for m in (0.8, 0.9, 1.0, 1.1, 1.2):
        mt = sum(abs(sig(r["score"]) - sig(r["eval"] * m / mul)) for r in rows[::10]) / len(rows[::10])
        print(f"  mean t at mul {m:.1f}: {mt:.5f}")
    print(f"mean t {sum(r['t'] for r in rows)/n:.5f}; mean |s-e| {sum(r['tcp'] for r in rows)/n:.1f} cp; "
          f"large t {sum(r['t'] > LARGE_T for r in rows)/n:.2%}; cp>100 {sum(r['tcp'] > 100 for r in rows)/n:.2%}")
    fit, test = rows[0::2], rows[1::2]
    t = [r["t"] for r in test]
    rt = ranks(t)
    rtcp = ranks([r["tcp"] for r in test])
    lt = [r["t"] > LARGE_T for r in test]
    lcp = [r["tcp"] > 100 for r in test]

    cells = cell_model(fit, cell)
    preds = {}
    # signals: direction chosen on the fit rows (Spearman sign)
    fit_rt = ranks([r["t"] for r in fit])
    for name, f in {**CHEAP, **SIGNALS}.items():
        sgn = 1.0 if pearson(ranks([f(r) for r in fit]), fit_rt) >= 0 else -1.0
        preds[("+" if sgn > 0 else "-") + name] = [sgn * f(r) for r in test]
    preds["CELLS (cheap baseline)"] = [cells(r) for r in test]
    # linear models on standardised features
    internal = list(SIGNALS.values())
    lin_int, _ = linear_model(fit, internal)
    preds["LIN internal only"] = [lin_int(r) for r in test]
    # cells residual + internal (additive on top of the cell prediction)
    feats_ci = [cells] + internal
    lin_ci, w = linear_model(fit, feats_ci)
    preds["LIN cells + internal"] = [lin_ci(r) for r in test]
    lin_c, _ = linear_model(fit, [cells] + list(CHEAP.values()))
    preds["LIN cells + cheap (control)"] = [lin_c(r) for r in test]
    # additive models: every feature quantile-binned, then linear (fair cheap control)
    gc = [cells] + [binned(fit, f) for f in CHEAP_GAM.values()]
    gi = [binned(fit, f) for f in SIGNALS.values()]
    gam_c, _ = linear_model(fit, gc)
    gam_ci, wg = linear_model(fit, gc + gi)
    gam_i, _ = linear_model(fit, gi)
    preds["GAM cheap (control)"] = [gam_c(r) for r in test]
    preds["GAM internal only"] = [gam_i(r) for r in test]
    preds["GAM cheap + internal"] = [gam_ci(r) for r in test]
    gf = [binned(fit, SIGNALS[k]) for k in FREE]
    gam_cf, _ = linear_model(fit, gc + gf)
    preds["GAM cheap + free internal"] = [gam_cf(r) for r in test]
    for one in ["z1 active", "z1 dead", "acc saturated", "expert mean |diff|", "head opposes linear", "z1 std"]:
        g1, _ = linear_model(fit, gc + [binned(fit, SIGNALS[one])])
        preds["GAM cheap + " + one] = [g1(r) for r in test]
    # cell model x quintile of the best internal combination
    li = [lin_int(r) for r in fit]
    qe = quantile_edges(li, 5)
    cq = cell_model(fit, lambda r: cell(r) + (bin_of(lin_int(r), qe),))
    preds["CELLS x internal-quintile"] = [cq(r) for r in test]

    resid = [a - b for a, b in zip(t, preds["CELLS (cheap baseline)"])]
    rres = ranks(resid)
    print(f"\nscored on {len(test)} odd rows; models fit on even rows")
    print(f"{'predictor':34s} | sp t   | sp cp  | AUC t  | AUC cp | top10 t | sp resid")
    res = {}
    for name, p in preds.items():
        rp = ranks(p)
        res[name] = (pearson(rp, rt), auc(rp, lt))
        print(f"{name:34s} | {res[name][0]:+.3f} | {pearson(rp, rtcp):+.3f} | {res[name][1]:.4f} | {auc(rp, lcp):.4f} |"
              f" {top_capture(p, lt):.3f}   | {pearson(rp, rres):+.3f}")
    mse = lambda p: sum((a - b) ** 2 for a, b in zip(p, t)) / len(t)
    var = mse([sum(t) / len(t)] * len(t))
    for name in [k for k in preds if k.startswith(("CELLS", "LIN", "GAM"))]:
        print(f"R^2 {name:34s}: {1 - mse(preds[name]) / var:.4f}")
    # paired AUC differences over 10 disjoint folds of the test rows
    def fold_ci(a, b):
        ds = []
        for k in range(10):
            idx = range(k, len(test), 10)
            lab = [lt[i] for i in idx]
            ds.append(auc(ranks([preds[a][i] for i in idx]), lab) - auc(ranks([preds[b][i] for i in idx]), lab))
        m = sum(ds) / 10
        sd = math.sqrt(sum((d - m) ** 2 for d in ds) / 9)
        return m, 2.262 * sd / math.sqrt(10)
    print()
    for a, b in [("GAM cheap + internal", "CELLS (cheap baseline)"), ("GAM cheap + internal", "GAM cheap (control)"),
                 ("GAM cheap + free internal", "GAM cheap (control)"), ("GAM internal only", "GAM cheap (control)")] + \
                [(k, "GAM cheap (control)") for k in preds if k.startswith("GAM cheap + ") and k not in ("GAM cheap + internal", "GAM cheap + free internal")]:
        m, h = fold_ci(a, b)
        print(f"AUC {a} - {b}: {m:+.4f} +- {h:.4f} (95%, 10 folds)")
    if boot:
        rnd = random.Random(7)
        names = ["CELLS (cheap baseline)", "LIN internal only", "LIN cells + internal", "LIN cells + cheap (control)", "GAM cheap (control)", "GAM cheap + internal"]
        rk = {k: ranks(preds[k]) for k in names}
        diffs = {k: [] for k in names[1:]}
        m = len(test)
        for _ in range(boot):
            idx = [rnd.randrange(m) for _ in range(m // 4)]
            lab = [lt[i] for i in idx]
            base = auc(ranks([rk[names[0]][i] for i in idx]), lab)
            for k in names[1:]:
                diffs[k].append(auc(ranks([rk[k][i] for i in idx]), lab) - base)
        for k, d in diffs.items():
            d.sort()
            print(f"bootstrap AUC({k}) - AUC(cells): {sum(d)/len(d):+.4f}  95% [{d[int(.025*len(d))]:+.4f}, {d[int(.975*len(d))]:+.4f}] (n/4 resamples)")
    best = max((k for k in preds if k.startswith("LIN") or k.startswith("CELLS x") or k.startswith("GAM")), key=lambda k: res[k][1])
    c_auc = res["CELLS (cheap baseline)"][1]
    print(f"\nGATE: best combined '{best}': Spearman {res[best][0]:+.3f} (need >= 0.45), AUC {res[best][1]:.4f} vs cells {c_auc:.4f} "
          f"(+{res[best][1]-c_auc:.4f}, need >= +0.03)")
    print("internal-only:", f"Spearman {res['LIN internal only'][0]:+.3f}, AUC {res['LIN internal only'][1]:.4f}")
    print("GAM weights cheap+internal (standardised):", ", ".join(f"{nm}={wi:+.4f}" for nm, wi in zip(["cells"] + list(CHEAP_GAM) + list(SIGNALS), wg)))
    print("linear weights cells+internal (standardised):", ", ".join(f"{nm}={wi:+.4f}" for nm, wi in zip(["cells"] + list(SIGNALS), w)))


if __name__ == "__main__":
    main()
