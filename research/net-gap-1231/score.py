#!/usr/bin/env python3
"""Static values against the judges: score.py > table. Squared error x 10,000 in expected score, each program's scale fitted on the other half of the games; difference from ours, 95% by game."""
import glob, gzip, json, numpy as np, os, zlib
J = ("plentychess-8.0.0", "obsidian-16.0")
sig = lambda v, k: 1 / (1 + np.exp(-np.clip(v / k, -40, 40)))
def fit(v, t, w=None):
    lo, hi = np.log(40), np.log(2500)  # golden section on the scale
    f = lambda x: np.mean((sig(v, np.exp(x)) - t) ** 2)
    for _ in range(40):
        a, b = lo + .382 * (hi - lo), lo + .618 * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return float(np.exp((lo + hi) / 2))
def load(p):
    rows = [l.rstrip("\n").split("\t") for l in open(f"pos/{p}.tsv")]; fen = open(f"pos/{p}.fen").read().splitlines()
    d = dict(game=np.array([r[0] for r in rows]), a=np.array([float(r[1]) for r in rows]), b=np.array([float(r[2]) for r in rows]), kind=np.array([r[3] for r in rows]), fen=fen)
    d["half"] = np.array([zlib.crc32(g.encode()) & 1 for g in d["game"]])
    return d
def judge_scale():
    """Each judge's scale on the results of the Lc0 games."""
    t = [l.split("\t") for l in gzip.open("jud/t80.tsv.gz", "rt").read().splitlines()]; k = []
    for j in J:
        v, r = [], []
        for f in glob.glob(f"jud/t80j/**/t80j.{j}.*.txt.gz", recursive=True):
            for l in gzip.open(f, "rt"):
                i, s, *_ = l.split("\t")
                if s != "None": v.append(float(s)); r.append(float(t[int(i)][2]))
        k.append(fit(np.array(v), np.array(r)))
    return k
def feats(fens):
    P = dict(p=0, n=1, b=1, r=2, q=4, k=0); V = dict(p=1, n=3, b=3, r=5, q=9, k=0)
    ph, mat, q, pw = [], [], [], []
    for f in fens:
        b = f.split()[0]; ph.append(sum(P.get(c.lower(), 0) for c in b)); mat.append(abs(sum((1 if c.isupper() else -1) * V.get(c.lower(), 0) for c in b)))
        q.append(("q" in b) + ("Q" in b)); pw.append(b.count("p") + b.count("P"))
    return map(np.array, (ph, mat, q, pw))
def boot(d, g, n=400, seed=1):
    u, inv = np.unique(g, return_inverse=True); s = np.bincount(inv, d); c = np.bincount(inv); r = np.random.default_rng(seed)
    w = r.multinomial(len(u), np.full(len(u), 1 / len(u)), n); x = (w @ s) / (w @ c); return np.percentile(x, [2.5, 97.5])
if __name__ == "__main__":
    KJ = judge_scale(); print("judges' scales", [round(k) for k in KJ]); MUL = {}
    for p in ("lc0", "games"):
        d = load(p); ta, tb = sig(d["a"], KJ[0]), sig(d["b"], KJ[1]); T = (ta + tb) / 2
        E = [os.path.basename(f) for f in glob.glob(f"st/{p}/*")]; E.sort(key=lambda e: (e != "rd", e)); V, P = {}, {}
        ph, mat, q, pw = feats(d["fen"]); Q = d["kind"] == "Q"
        for e in E:
            v = np.array([0. if x == "-" else float(x) for x in open(f"st/{p}/{e}").read().split()])
            if len(v) != len(T): continue
            if np.abs(v).mean() < 20: v *= 100  # printed in pawns
            if e == "rd" : own = v
            c = np.corrcoef(np.clip(v, -2000, 2000) , T)[0, 1]
            if c < .5: print("VIEW?", e, c)
            V[e] = v; P[e] = np.empty(len(T))
            for h in (0, 1):
                m = Q & (d["half"] != h); P[e][d["half"] == h] = sig(v[d["half"] == h], fit(v[m], T[m]))
            MUL.setdefault(e, []).append(fit(v[Q], T[Q]))
        sel = [("all quiet", Q), ("18-24", Q & (ph >= 18)), ("8-17", Q & (ph >= 8) & (ph < 18)), ("0-7", Q & (ph < 8)), ("queens", Q & (q > 0)), ("no queens", Q & (q == 0)), ("level material", Q & (mat == 0)), ("1-2", Q & (mat > 0) & (mat < 3)), ("3+", Q & (mat >= 3)),
               ("truth .4-.6", Q & (abs(T - .5) <= .1)), (".2-.8 rest", Q & (abs(T - .5) > .1) & (abs(T - .5) <= .3)), ("decided", Q & (abs(T - .5) > .3))]
        if (~Q).any(): sel.append(("tactical", ~Q))
        print(f"\n## {p}: {len(T)} positions\n| net | " + " | ".join(n for n, _ in sel) + " | PlentyChess / Obsidian alone |\n|" + "---|" * (len(sel) + 2))
        print("| positions | " + " | ".join(str(int(m.sum())) for _, m in sel) + " | |")
        er = {e: 1e4 * (P[e] - T) ** 2 for e in P}
        for e in P:
            if e == "rd": print("| **ours** | " + " | ".join(f"{er['rd'][m].mean():.1f}" for _, m in sel) + " | |"); continue
            c = []
            for i, (_, m) in enumerate(sel):
                x = er[e] - er["rd"]; lo, hi = boot(x[m], d["game"][m]); c.append(f"{x[m].mean():+.1f} [{lo:+.1f}, {hi:+.1f}]")
            al = [1e4 * np.mean((P[e][Q] - t[Q]) ** 2 - (P["rd"][Q] - t[Q]) ** 2) for t in (ta, tb)]
            print(f"| {e} | " + " | ".join(c) + f" | {al[0]:+.1f} / {al[1]:+.1f} |")
        # order of two positions of one game that both judges put at least 0.05 apart, White's view; and the error left once each game's mean error is taken out
        w = np.array([f.split()[1] == "w" for f in d["fen"]]); W = lambda x: np.where(w, x, 1 - x); by = {}
        for i in np.flatnonzero(Q): by.setdefault(d["game"][i], []).append(i)
        rng = np.random.default_rng(5); prs = [(i, j) for v in by.values() if len(v) > 1 for i, j in (rng.choice(v, 2, replace=False) for _ in range(min(20, 2 * len(v))))]
        A, B = map(np.array, zip(*prs)); da, db = W(ta)[A] - W(ta)[B], W(tb)[A] - W(tb)[B]; ok = (np.minimum(da, db) > .05) | (np.maximum(da, db) < -.05); A, B, up = A[ok], B[ok], da[ok] > 0
        print(f"\nOrder of {len(A)} pairs of one game right; share of the error that is one offset a game (White's view): ")
        for e in P:
            x = W(P[e]); r = ((x[A] > x[B]) == up); r0 = ((W(P['rd'])[A] > W(P['rd'])[B]) == up); lo, hi = boot(r.astype(float) - r0, d["game"][A]); z = x - W(T); tot = np.mean([z[v].var(ddof=0) + z[v].mean() ** 2 for v in by.values()]); off = np.mean([z[v].mean() ** 2 for v in by.values()])
            print(f"  {e}: {100 * r.mean():.2f}% ({100 * (r.mean() - r0.mean()):+.2f} [{100 * lo:+.2f}, {100 * hi:+.2f}]); by game: total {1e4 * tot:.1f}, offset {1e4 * off:.1f}, within {1e4 * (tot - off):.1f}")
        C = [e for e in P if e != "rd"]; m = Q
        print("\nCorrelation of errors with ours; error of the mean of ours and theirs, against the better: ")
        for e in C: print(f"  {e}: {np.corrcoef(P['rd'][m] - T[m], P[e][m] - T[m])[0, 1]:.3f}; {1e4 * np.mean(((P['rd'] + P[e]) / 2 - T)[m] ** 2):.1f} v {min(er['rd'][m].mean(), er[e][m].mean()):.1f}")
    print("\nMultipliers to our scale (lc0, games, mean):"); out = {}
    for e, k in MUL.items(): r = [a / b for a, b in zip(MUL["rd"], k)]; out[e] = round(float(np.mean(r)), 4); print(f"  {e}: {' '.join(f'{x:.4f}' for x in r)} -> {out[e]}")
    json.dump(out, open("mul.json", "w"), indent=0)
