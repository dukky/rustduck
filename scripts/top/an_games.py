#!/usr/bin/env python3
"""Section 1: where the points go. an_games.py SEL.jsonl.gz SCAN_DIR OUT_DIR"""
import collections, glob, gzip, json, math, os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import Board, phase_of
J = ["plentychess-8.0.0", "obsidian-16.0"]
sig = lambda x: 1 / (1 + math.exp(-max(-40, min(40, x))))
games = [json.loads(l) for l in gzip.open(sys.argv[1], "rt")]
lab = {}
for j in J:
    d = lab[j] = {}
    for f in glob.glob(f"{sys.argv[2]}/**/scan.{j}.*.txt.gz", recursive=True):
        for l in gzip.open(f, "rt"):
            i, s, *_ = l.split("\t")
            if s != "None": d[i] = int(s)
for g in games:
    b = Board(g["fen"]); g["ph"], g["q"], g["w"], g["no"] = [], [], [], []
    for m in g["mv"] + [None]:
        f = b.fen(); g["ph"].append(phase_of(f)); g["q"].append("q" in f.split()[0].lower()); g["w"].append(b.w); g["no"].append(b.full)
        if m: b.make(b.from_uci(m[0]))


def fit2(rows):
    """result = sig(cp / k + c * side): Newton on (1/k, c)."""
    a, c = 1 / 250, 0.0
    for _ in range(25):
        g0 = g1 = h00 = h01 = h11 = 0.0
        for x, s, t in rows:
            p = sig(a * x + c * s); e = t - p; w = p * (1 - p) + 1e-9
            g0 += e * x; g1 += e * s; h00 += w * x * x; h01 += w * x * s; h11 += w * s * s
        D = h00 * h11 - h01 * h01
        a += (g0 * h11 - g1 * h01) / D; c += (g1 * h00 - g0 * h01) / D
    return a, c


K = {}
for j in J:
    rows = []
    for g in games:
        for i in range(0, len(g["mv"]), 5):
            s = lab[j].get(f"{g['tag']}|{g['id']}|{i}")
            if s is not None:
                us = g["w"][i] == g["white"]
                rows.append((max(-2000, min(2000, s if us else -s)), 1, g["res"]))
    K[j] = fit2(rows); print(f"{j}: scale {1 / K[j][0]:.0f} cp, side constant {K[j][1]:+.2f}")
json.dump({j: 1 / K[j][0] for j in J}, open(sys.argv[3] + "/judge-scales.json", "w"))
for g in games:
    n = len(g["mv"]); g["E"] = {}
    for j in J:
        v = []
        for i in range(n + 1):
            s = lab[j].get(f"{g['tag']}|{g['id']}|{i}")
            v.append(None if s is None else sig((s if g["w"][i] == g["white"] else -s) * K[j][0]))
        for i in range(n + 1):
            if v[i] is None: v[i] = v[i - 1] if i else 0.5
        if g["term"] == "normal": v[n] = g["res"]
        g["E"][j] = v
    g["E"]["mean"] = [sum(x) / 2 for x in zip(*[g["E"][j] for j in J])]
PH = lambda x: "opening" if x >= 18 else "middlegame" if x >= 8 else "endgame"


def account(g, key):
    """Points by (who, phase, size, queens): drops of each side; `end` = result minus the last judgement."""
    e, r = g["E"][key], collections.Counter()
    for i in range(len(g["mv"])):
        us = g["w"][i] == g["white"]
        d = e[i] - e[i + 1] if us else e[i + 1] - e[i]
        who, s = ("us" if us else "them"), (-1 if us else 1)
        r[who] += d; r["net " + PH(g["ph"][i])] += s * d
        r["net " + ("queens on" if g["q"][i] else "queens off")] += s * d
        m = g["no"][i]
        r["net move " + ("<20" if m < 20 else "20-39" if m < 40 else "40-59" if m < 60 else "60+")] += s * d
        z = "large" if d >= .10 else "middle" if d >= .03 else "small"
        r[f"{who} {z}"] += d; r["net " + z] += s * d; r[f"n {who} {z}"] += 1; r["n " + who] += 1
        r[f"n {who} {PH(g['ph'][i])}"] += 1
    r["end"] = g["res"] - e[-1]; r["start"] = e[0]; r["total"] = g["res"] - e[0]
    return r


def ci(gs, f, reps=1000):
    by = collections.defaultdict(list)
    for g, x in zip(gs, f): by[g["rnd"] + g["tag"]].append(x)
    v = [(sum(x), len(x)) for x in by.values()]; rng = random.Random(3); o = []
    for _ in range(reps):
        s = rng.choices(v, k=len(v)); o.append(sum(a for a, _ in s) / sum(b for _, b in s))
    o.sort(); return sum(f) / len(f), o[int(.025 * reps)], o[int(.975 * reps)]


fmt = lambda t: f"{100 * t[0]:+.1f} [{100 * t[1]:+.1f}, {100 * t[2]:+.1f}]"
tags = [e + n for n in ("-25k", "-500k") for e in ("sf", "gaia", "tri", "inc")]
sets = [(t, [g for g in games if g["tag"] == t]) for t in tags] + [("all" + n, [g for g in games if g["tag"].endswith(n)]) for n in ("-25k", "-500k")]
rows = ["total", "end", "net opening", "net middlegame", "net endgame", "net queens on", "net queens off", "net move <20", "net move 20-39", "net move 40-59", "net move 60+", "net large", "net middle", "net small"]
print("\nPoints a game in hundredths, our side; mean of the judges [95% by pair]\n| match | " + " | ".join(rows) + " |")
for t, gs in sets:
    A = [account(g, "mean") for g in gs]
    print(f"| {t} ({len(gs)}) | " + " | ".join(fmt(ci(gs, [a[r] for a in A])) for r in rows) + " |")
print("\nPhase split by each judge alone (sign check)")
for t, gs in sets:
    for j in J:
        A = [account(g, j) for g in gs]
        print(t, j, " ".join(f"{r[4:]} {100 * sum(a[r] for a in A) / len(A):+.1f}" for r in ("net opening", "net middlegame", "net endgame", "net large", "net middle", "net small")))
print("\nPer 100 moves of the side: net loss a move in phases (our drop a move minus theirs, hundredths), and large mistakes a game us/them")
for t, gs in sets:
    A = [account(g, "mean") for g in gs]; S = lambda k: sum(a[k] for a in A)
    print(t, " ".join(f"{p}: {-100 * S('net ' + p) / max(1, S('n us ' + p)):.2f} (moves {S('n us ' + p) / len(A):.0f})" for p in ("opening", "middlegame", "endgame")),
          f"| large a game: {S('n us large') / len(A):.2f} / {S('n them large') / len(A):.2f}")
print("\nLosses: one large mistake / several / slow decline; thrown away")
for t, gs in sets:
    c = collections.Counter(); big = 0
    for g in gs:
        e = g["E"]["mean"]; n = len(g["mv"])
        ours = [e[i] - e[i + 1] for i in range(n) if g["w"][i] == g["white"]]
        if g["res"] == 0:
            c["loss"] += 1; m = max(ours); net = e[0] - 0
            c["one" if m >= .5 * net and m >= .10 else "slow" if m < .10 else "several"] += 1
            c["start lost"] += e[0] < .3
        hi, lo = max(e), min(e)
        c["had80"] += hi >= .8; c["win thrown"] += hi >= .8 and g["res"] < 1
        c["their80"] += lo <= .2; c["their win thrown"] += lo <= .2 and g["res"] > 0
        late = [e[i] for i in range(n + 1) if g["no"][i] > 20]
        c["had draw"] += bool(late) and max(late) >= .4; c["draw thrown"] += bool(late) and max(late) >= .4 and g["res"] == 0
        c["they had draw"] += bool(late) and min(late) <= .6; c["their draw thrown"] += bool(late) and min(late) <= .6 and g["res"] == 1
    L = c["loss"]
    print(f"| {t} | {L} | {c['one'] / L:.0%} | {c['several'] / L:.0%} | {c['slow'] / L:.0%} | {c['win thrown']}/{c['had80']} | {c['their win thrown']}/{c['their80']} | {c['draw thrown']}/{c['had draw']} | {c['their draw thrown']}/{c['they had draw']} |")
print("\nWhere the scores part (0.15 for two moves of each)")
KS = {}
for t in tags:
    gs = [g for g in games if g["tag"] == t]
    for who in (0, 1):
        r = [(m[1], 1, g["res"] if who == 0 else 1 - g["res"]) for g in gs for i, m in enumerate(g["mv"]) if m[1] is not None and (g["w"][i] == g["white"]) == (who == 0) and i % 3 == 0]
        KS[t, who] = fit2(r)
tot = collections.defaultdict(collections.Counter)
for g in games:
    us = th = None; run = 0; fs = None
    for i, m in enumerate(g["mv"]):
        if m[1] is None: continue
        me = g["w"][i] == g["white"]
        if me: us = sig(m[1] * KS[g["tag"], 0][0])
        else: th = 1 - sig(m[1] * KS[g["tag"], 1][0])
        if us is None or th is None: continue
        if abs(us - th) >= .15:
            run += 1
            if run == 1: fs = (i, us, th)
            if run == 4: break
        else: run = 0
    c = tot[g["tag"]]; c["games"] += 1
    if run >= 4:
        i, u, h = fs; e = g["E"]["mean"][min(i + 1, len(g["mv"]))]; c["part"] += 1
        c["phase " + PH(g["ph"][i])] += 1; c["we higher"] += u > h
        c["they right"] += abs(h - e) < abs(u - e); c["they right by result"] += (g["res"] > (u + h) / 2) == (h > u)
        c["we higher, they right"] += u > h and abs(h - e) < abs(u - e)
for t in tags:
    c = tot[t]; p = max(1, c["part"])
    print(f"| {t} | {c['part']}/{c['games']} | " + " | ".join(f"{c['phase ' + x] / p:.0%}" for x in ("opening", "middlegame", "endgame")) + f" | {c['we higher'] / p:.0%} | {c['they right'] / p:.0%} | {c['they right by result'] / p:.0%} |")
