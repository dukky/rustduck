#!/usr/bin/env python3
"""Added after the first direct matches (exploratory): static values on quiet against tactical positions (a capture or promotion that
gains or holds material is there), not in check. an_tactical.py T80.tsv.gz STATIC_DIR SCANFEN.tsv.gz SCANST_DIR SCAN_DIR OUT_DIR"""
import glob, gzip, json, os, sys, zlib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from an_static import load, boot, sig, fit, sq, ll, ENG
pos = [l.split("\t") for l in gzip.open(sys.argv[1], "rt").read().splitlines()]
q = [l.split() for l in load(sys.argv[2], "t80", "quiet")]
test = lambda g: (int(g) * 2654435761) % 1000 >= 500
E = {e: load(sys.argv[2], "t80", e) for e in ENG}
print("Lc0 games, log-loss x 10,000 against the result, difference from Rustduck 1.1; one scale from both kinds")
fi = [i for i in range(len(pos)) if q[i][1] == "0" and not test(pos[i][0])][::4]
for nm, t in (("quiet", "0"), ("tactical", "1")):
    te = [i for i in range(len(pos)) if q[i][1] == "0" and q[i][2] == t and test(pos[i][0])]; r = []
    for e in ENG:
        k = fit([float(E[e][i]) for i in fi], [float(pos[i][2]) for i in fi], ll)
        L = {i: ll(sig(float(E[e][i]) / k), float(pos[i][2])) for i in te}
        if e == "rd11": B = L; r.append(f"ours {1e4 * sum(L.values()) / len(te):.0f}"); continue
        a, b, lo, hi, _ = boot([(pos[i][0], L[i], B[i]) for i in te], 300); r.append(f"{e} {1e4 * (a - b):+.0f} [{1e4 * lo:+.0f}, {1e4 * hi:+.0f}]")
    print(nm, len(te), "; ".join(r))
J = ["plentychess-8.0.0", "obsidian-16.0"]; SC = json.load(open(sys.argv[6] + "/judge-scales.json"))
pos = [l.split("\t") for l in gzip.open(sys.argv[3], "rt").read().splitlines()]
lab = {j: {} for j in J}
for j in J:
    for f in glob.glob(f"{sys.argv[5]}/**/scan.{j}.*.txt.gz", recursive=True):
        for l in gzip.open(f, "rt"):
            i, s, *_ = l.split("\t")
            if s != "None": lab[j][i] = sig(int(s) / SC[j])
q = [l.split() for l in load(sys.argv[4], "scanfen", "quiet")]
E = {e: load(sys.argv[4], "scanfen", e) for e in ENG}
ok = [i for i in range(len(pos)) if q[i][1] == "0" and all(pos[i][0] in lab[j] for j in J)]
g = {i: pos[i][0].rsplit("|", 1)[0] for i in ok}; mt = {i: (lab[J[0]][pos[i][0]] + lab[J[1]][pos[i][0]]) / 2 for i in ok}
fi = [i for i in ok if zlib.crc32(g[i].encode()) % 2 == 0][::4]; te = [i for i in ok if zlib.crc32(g[i].encode()) % 2]
print("Match games, squared error x 10,000 against the judges")
K = {e: fit([float(E[e][i]) for i in fi], [mt[i] for i in fi], sq) for e in ENG}
for nm, t in (("quiet", "0"), ("tactical", "1")):
    s = [i for i in te if q[i][2] == t]; r = []
    for e in ENG:
        L = {i: sq(sig(float(E[e][i]) / K[e]), mt[i]) for i in s}
        if e == "rd11": B = L; r.append(f"ours {1e4 * sum(L.values()) / len(s):.0f}"); continue
        a, b, lo, hi, _ = boot([(g[i], L[i], B[i]) for i in s], 300); r.append(f"{e} {1e4 * (a - b):+.0f} [{1e4 * lo:+.0f}, {1e4 * hi:+.0f}]")
    print(nm, len(s), "; ".join(r))
