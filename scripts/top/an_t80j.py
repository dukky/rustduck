#!/usr/bin/env python3
"""Section 2, first set against the judges at 1M nodes. an_t80j.py T80.tsv.gz STATIC_DIR JUDGE_DIR OUT_DIR"""
import glob, gzip, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import phase_of
from an_static import load, boot, sig, fit, sq, ENG
J = ["plentychess-8.0.0", "obsidian-16.0"]
pos = [l.split("\t") for l in gzip.open(sys.argv[1], "rt").read().splitlines()]
SC = json.load(open(sys.argv[4] + "/judge-scales.json"))
lab = {j: {} for j in J}
for j in J:
    for f in glob.glob(f"{sys.argv[3]}/**/t80j.{j}.*.txt.gz", recursive=True):
        for l in gzip.open(f, "rt"):
            i, s, *_ = l.split("\t")
            if s != "None": lab[j][int(i)] = int(s)
idx = sorted(set(lab[J[0]]) & set(lab[J[1]]))
E = {e: load(sys.argv[2], "t80", e) for e in ENG}
T = {j: {i: sig(lab[j][i] / SC[j]) for i in idx} for j in J}
mt = {i: (T[J[0]][i] + T[J[1]][i]) / 2 for i in idx}
fold = {i: int(pos[i][0]) % 2 for i in idx}
err = {}; ej = {j: {} for j in J}
for e, v in E.items():                    # scale fitted on one half of the games, scored on the other, both ways
    k = [fit([float(v[i]) for i in idx if fold[i] != h], [mt[i] for i in idx if fold[i] != h], sq) for h in (0, 1)]
    p = {i: sig(float(v[i]) / k[fold[i]]) for i in idx}
    err[e] = {i: sq(p[i], mt[i]) for i in idx}
    for j in J: ej[j][e] = {i: sq(p[i], T[j][i]) for i in idx}
ph = {i: phase_of(pos[i][1]) for i in idx}
sel = [("all", lambda i: 1), ("opening", lambda i: ph[i] >= 18), ("middlegame", lambda i: 8 <= ph[i] < 18), ("endgame", lambda i: ph[i] < 8),
       ("0.4 to 0.6", lambda i: .4 <= mt[i] <= .6), ("0.2 to 0.8, rest", lambda i: .2 <= mt[i] <= .8 and not .4 <= mt[i] <= .6), ("decided", lambda i: not .2 <= mt[i] <= .8)]
sub = [[i for i in idx if f(i)] for _, f in sel]
print("Squared error x 10,000 against the judges at 1M nodes, quiet Lc0 positions; difference from Rustduck 1.1")
print("| engine | " + " | ".join(n for n, _ in sel) + " | each judge alone |")
print("| positions | " + " | ".join(str(len(s)) for s in sub) + " | |")
print("| Rustduck 1.1 | " + " | ".join(f"{1e4 * sum(err['rd11'][i] for i in s) / len(s):.1f}" for s in sub) + " | |")
for e in E:
    if e == "rd11": continue
    c = []
    for s in sub:
        a, b, lo, hi, _ = boot([(pos[i][0], err[e][i], err["rd11"][i]) for i in s]); c.append(f"{1e4 * (a - b):+.1f} [{1e4 * lo:+.1f}, {1e4 * hi:+.1f}]")
    print(f"| {e} | " + " | ".join(c) + " | " + " ".join(f"{1e4 * sum(ej[j][e][i] - ej[j]['rd11'][i] for i in idx) / len(idx):+.1f}" for j in J) + " |")
