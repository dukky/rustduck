#!/usr/bin/env python3
"""Section 2, second set: static evaluations against the judges' searches on quiet match positions.
an_judged.py SCANFEN.tsv.gz STATIC_DIR SCAN_DIR OUT_DIR"""
import glob, gzip, json, os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import phase_of
from an_static import load, boot, sig, fit, sq, ENG
J = ["plentychess-8.0.0", "obsidian-16.0"]
pos = [l.split("\t") for l in gzip.open(sys.argv[1], "rt").read().splitlines()]
SC = json.load(open(sys.argv[4] + "/judge-scales.json"))
lab = {j: {} for j in J}
for j in J:
    for f in glob.glob(f"{sys.argv[3]}/**/scan.{j}.*.txt.gz", recursive=True):
        for l in gzip.open(f, "rt"):
            i, s, *_ = l.split("\t")
            if s != "None": lab[j][i] = int(s)
q = [l.split() for l in load(sys.argv[2], "scanfen", "quiet")]
E = {e: load(sys.argv[2], "scanfen", e) for e in ENG}
E = {e: v for e, v in E.items() if len(v) == len(pos)}
idx = [i for i in range(len(pos)) if q[i][1] == "0" and q[i][2] == "0" and all(pos[i][0] in lab[j] for j in J) and all(v[i] != "-" for v in E.values())]
gm = {i: pos[i][0].rsplit("|", 1)[0] for i in idx}
import zlib
fi = [i for i in idx if zlib.crc32(gm[i].encode()) % 2 == 0]; te = [i for i in idx if zlib.crc32(gm[i].encode()) % 2]
T = {j: {i: sig(lab[j][pos[i][0]] / SC[j]) for i in idx} for j in J}
mt = {i: (T[J[0]][i] + T[J[1]][i]) / 2 for i in idx}
K = {e: fit([float(v[i]) for i in fi[::3]], [mt[i] for i in fi[::3]], sq) for e, v in E.items()}
json.dump(K, open(sys.argv[4] + "/scales-judged.json", "w"))
print(len(idx), "quiet positions,", len(te), "in the test half; scales", {e: round(k) for e, k in K.items()})
ph = {i: phase_of(pos[i][1]) for i in te}
mat = {i: abs(sum({"p": 1, "n": 3, "b": 3, "r": 5, "q": 9}.get(c.lower(), 0) * (1 if c.isupper() else -1) for c in pos[i][1].split()[0])) for i in te}
sel = [("all", lambda i: 1), ("opening", lambda i: ph[i] >= 18), ("middlegame", lambda i: 8 <= ph[i] < 18), ("endgame", lambda i: ph[i] < 8),
       ("0.4 to 0.6", lambda i: .4 <= mt[i] <= .6), ("0.2 to 0.8, rest", lambda i: .2 <= mt[i] <= .8 and not .4 <= mt[i] <= .6), ("decided", lambda i: not .2 <= mt[i] <= .8),
       ("material level", lambda i: mat[i] == 0), ("1 or 2 pawns", lambda i: mat[i] in (1, 2)), ("3 and more", lambda i: mat[i] >= 3)]
sub = [[i for i in te if f(i)] for _, f in sel]
print("\nSquared error x 10,000 against the mean of the judges; difference from Rustduck 1.1 [95% by game]; last: each judge alone, all positions")
print("| engine | " + " | ".join(n for n, _ in sel) + " | " + " | ".join(J) + " |")
print("| positions | " + " | ".join(str(len(s)) for s in sub) + " | | |")
err = {e: {i: sq(sig(float(E[e][i]) / K[e]), mt[i]) for i in te} for e in E}
print("| Rustduck 1.1 | " + " | ".join(f"{1e4 * sum(err['rd11'][i] for i in s) / max(1, len(s)):.1f}" for s in sub) + " | | |")
for e in E:
    if e == "rd11": continue
    c = []
    for s in sub:
        a, b, lo, hi, n = boot([(gm[i], err[e][i], err["rd11"][i]) for i in s], 500); c.append(f"{1e4 * (a - b):+.1f} [{1e4 * lo:+.1f}, {1e4 * hi:+.1f}]")
    for j in J:
        d = [sq(sig(float(E[e][i]) / K[e]), T[j][i]) - sq(sig(float(E["rd11"][i]) / K["rd11"]), T[j][i]) for i in te]; c.append(f"{1e4 * sum(d) / len(d):+.1f}")
    print(f"| {e} | " + " | ".join(c) + " |")
# order of two positions of one game, at least 0.05 apart for both judges
by = {}
for i in te: by.setdefault(gm[i], []).append(i)
rng = random.Random(5); pairs = []
for g, v in by.items():
    for _ in range(min(60, len(v) * 3)):
        a, b = rng.sample(v, 2) if len(v) > 1 else (v[0], v[0])
        fl = lambda i, x: x if pos[i][1].split()[1] == "w" else 1 - x
        d = [fl(a, T[j][a]) - fl(b, T[j][b]) for j in J]
        if min(d) >= .05 or max(d) <= -.05: pairs.append((g, a, b, d[0] > 0))
def right(e, a, b, up):
    f = lambda i: float(E[e][i]) * (1 if pos[i][1].split()[1] == "w" else -1)
    return 1.0 if (f(a) > f(b)) == up and f(a) != f(b) else 0.0
print(f"\nSame-game order, {len(pairs)} pairs: ", end="")
for e in E:
    a, b, lo, hi, _ = boot([(g, right(e, x, y, u), right("rd11", x, y, u)) for g, x, y, u in pairs], 300)
    print(f"{e} {a:.4f} ({a - b:+.4f} [{lo:+.4f}, {hi:+.4f}])", end="; ")
print()
