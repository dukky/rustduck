#!/usr/bin/env python3
"""Section 5: quality of the chosen moves. an_search.py PICK.jsonl.gz SEARCH_DIR AFTER_DIR STATIC_DIR"""
import collections, glob, gzip, json, math, os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import Board, phase_of
from an_static import load, boot, sig
J = ["plentychess-8.0.0", "obsidian-16.0"]
SC = json.load(open(sys.argv[4] + "/judge-scales.json"))     # centipawns per unit, results of games
KS = json.load(open(sys.argv[4] + "/scales-judged.json"))    # static scales against the judges
pick = [json.loads(l) for l in gzip.open(sys.argv[1], "rt")]
mv, nodes, dep = collections.defaultdict(dict), collections.defaultdict(list), collections.defaultdict(list)
for f in glob.glob(sys.argv[2] + "/**/pick.*.txt.gz", recursive=True):
    p = os.path.basename(f)[5:].rsplit(".", 3)[0]            # engine.nodes
    for l in gzip.open(f, "rt"):
        i, s, m, d, n = l.rstrip("\n").split("\t"); mv[p][i] = m
        if n not in ("None", ""): nodes[p].append(int(n))
        if d not in ("None", ""): dep[p].append(int(d))
val = {j: {} for j in J}
for j in J:
    for f in glob.glob(f"{sys.argv[3]}/**/after.{j}.*.txt.gz", recursive=True):
        for l in gzip.open(f, "rt"):
            i, s, *_ = l.split("\t")
            if s != "None": val[j][i] = 1 - sig(int(s) / SC[j])
for x in pick:                                               # moves that end the game have no search
    for p in mv:
        k = x["id"] + "|" + mv[p].get(x["id"], "-")
        if k not in val[J[0]] and mv[p].get(x["id"], "-") != "-":
            b = Board(x["at"]); b.make(b.from_uci(mv[p][x["id"]]))
            v = 1.0 if b.in_check() else 0.5
            if not b.legal():
                for j in J: val[j][k] = v
best = {j: {} for j in J}
for j in J:
    for k, v in val[j].items():
        i = k.rsplit("|", 1)[0]; best[j][i] = max(best[j].get(i, 0), v)
loss = {j: {p: {i: best[j][i] - val[j][i + "|" + m] for i, m in mv[p].items() if i + "|" + m in val[j]} for p in mv} for j in J}
game = {x["id"]: "|".join(x["id"].split("|")[:3]) if x["id"][0] == "g" else x["id"] for x in pick}
ph = {x["id"]: (lambda v: "opening" if v >= 18 else "middlegame" if v >= 8 else "endgame")(phase_of(x["at"])) for x in pick}
st = {}
ENG = ["rd11", "stockfish-19", "gaia-4.5.2", "triumviratus-9.0", "incipit-0.7.0"]
root = {j: best[j] for j in J}
for e in ENG:
    v = load(sys.argv[4], "pickfen", e)
    st[e] = {x["id"]: (None if s == "-" else sig(float(s) / KS[e])) for x, s in zip(pick, v)}
print("real nodes and depth:", {p: (round(sum(v) / len(v)), round(sum(dep[p]) / len(dep[p]), 1)) for p, v in sorted(nodes.items())})
ok = [x["id"] for x in pick if all(x["id"] in loss[j][p] for j in J for p in mv)]
print(len(ok), "positions with every move judged")
mean = {p: {i: (loss[J[0]][p][i] + loss[J[1]][p][i]) / 2 for i in ok} for p in mv}
W = lambda s, p: 100 * sum(mean[p][i] for i in s) / len(s)
sets = [("all", ok), ("Lc0 games", [i for i in ok if i[0] == "t"]), ("match games", [i for i in ok if i[0] == "g"])] + [(p, [i for i in ok if ph[i] == p]) for p in ("opening", "middlegame", "endgame")] + \
       [("open (best 0.2 to 0.8)", [i for i in ok if .2 <= (best[J[0]][i] + best[J[1]][i]) / 2 <= .8])]
print("\nLoss a move, hundredths of a point\n| engine | " + " | ".join(f"{n} ({len(s)})" for n, s in sets) + " |")
for p in sorted(mv): print(f"| {p} | " + " | ".join(f"{W(s, p):.3f}" for _, s in sets) + " |")
for n in ("25000", "500000"):
    print(f"\nTheir loss minus ours at {n} nodes [95%], by judge, and with static evaluations equally near (0.03) or ours nearer")
    for e in ENG[1:]:
        r = []
        for nm, s in sets[:1] + sets[3:]:
            a, b, lo, hi, _ = boot([(game[i], mean[f"{e}.{n}"][i], mean[f"rd11.{n}"][i]) for i in s]); r.append(f"{nm} {100 * (a - b):+.3f} [{100 * lo:+.3f}, {100 * hi:+.3f}]")
        eq = [i for i in ok if st[e][i] is not None and st["rd11"][i] is not None and
              abs(st["rd11"][i] - (best[J[0]][i] + best[J[1]][i]) / 2) <= abs(st[e][i] - (best[J[0]][i] + best[J[1]][i]) / 2) + .03]
        eq2 = [i for i in eq if abs(abs(st["rd11"][i] - (best[J[0]][i] + best[J[1]][i]) / 2) - abs(st[e][i] - (best[J[0]][i] + best[J[1]][i]) / 2)) <= .03]
        for nm, s in (("static equal or ours nearer", eq), ("static equal", eq2)):
            a, b, lo, hi, k = boot([(game[i], mean[f"{e}.{n}"][i], mean[f"rd11.{n}"][i]) for i in s]); r.append(f"{nm} (n={k}) {100 * (a - b):+.3f} [{100 * lo:+.3f}, {100 * hi:+.3f}]")
        r.append("judges " + " ".join(f"{100 * sum(loss[j][e + '.' + n][i] - loss[j]['rd11.' + n][i] for i in ok) / len(ok):+.3f}" for j in J))
        print(e, "; ".join(r))
print("\nOur nodes for the same loss a move")
c = sorted((int(p.split(".")[1]), W(ok, p)) for p in mv if p.startswith("rd11"))
for e in ENG[1:]:
    for n in (25000, 500000):
        t = W(ok, f"{e}.{n}"); r = None
        for (a, x), (b, y) in zip(c, c[1:]):
            if x >= t >= y: r = math.exp(math.log(a) + (x - t) / (x - y) * math.log(b / a))
        print(e, n, f"loss {t:.3f}: ours needs", f"{r:.0f} = {r / n:.1f}x" if r else ("more than " + str(c[-1][0]) if t < c[-1][1] else "fewer than " + str(c[0][0])))
