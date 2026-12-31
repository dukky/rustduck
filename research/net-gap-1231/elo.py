#!/usr/bin/env python3
"""elo.py [-a] [PATTERN]: every arm from its finished batches, 95% by opening pair. A batch without its .done, or whose games are not whole, is named and left out (-a: whole pairs of running batches too).
elo.py --pair A B: arm A less arm B on the openings both played. elo.py --check FILE ROUNDS: is this batch whole?"""
import collections, glob, math, os, re, sys
def read(f):
    """{opening: [score of the arm with White, with Black]}, faults"""
    d, bad, w, fen = collections.defaultdict(list), [], None, None
    for l in open(f, errors="replace"):
        if l.startswith("[White "): w = l.split('"')[1]
        elif l.startswith("[FEN "): fen = l.split('"')[1]
        elif l.startswith("[Result "): res = l.split('"')[1]
        elif l.startswith("[Termination ") and re.search("abandon|illegal|disconnect|stall|time", l): bad.append(l.strip())
        elif l == "\n" and w:
            if res == "*": bad.append("a game without result")
            else: p = {"1-0": 1, "0-1": 0, "1/2-1/2": .5}[res]; d[fen].append((w == "arm", p if w == "arm" else 1 - p))
            w = None
    return d, bad
def whole(v): return len(v) == 2 and v[0][0] != v[1][0]
def check(f, r):
    d, bad = read(f); k = sum(whole(v) for v in d.values()); return (k == len(d) == r and not bad), f"{f}: {k} whole pairs of {len(d)} openings, {r} planned, faults {bad[:3]}"
def arms(pat, everything):
    R, n = collections.defaultdict(dict), collections.defaultdict(list)
    for f in sorted(glob.glob("games/*.pgn")):
        a = re.sub(r"-\d+\.pgn$", "", f[6:])
        if not re.search(pat, a): continue
        m = f[:-4] + ".done"; r = open(m).read().split() if os.path.exists(m) else []
        if r and r[0].isdigit() and int(r[0]) >= 10: ok, t = check(f, int(r[0]))
        else: ok, t = False, f"{f}: no marker"
        if not ok: print("LEFT OUT" if not everything else "running  ", t, file=sys.stderr)
        if not ok and not everything: continue
        for k, v in read(f)[0].items():
            if not whole(v): continue
            if k in R[a]: print("SAME OPENING TWICE", a, k, file=sys.stderr); continue
            R[a][k] = sum(x[1] for x in v) / 2
    return R
def el(p): return -400 * math.log10(1 / min(max(p, 1e-6), 1 - 1e-6) - 1)
def stat(x): m = sum(x) / len(x); return m, math.sqrt(sum((y - m) ** 2 for y in x) / (len(x) - 1) / len(x))
if __name__ == "__main__":
    a = sys.argv[1:]
    if a and a[0] == "--check": ok, t = check(a[1], int(a[2])); print(t); sys.exit(not ok)
    every = "-a" in a; a = [x for x in a if x != "-a"]
    if a and a[0] == "--pair":
        R = arms("", every); x, y = R[a[1]], R[a[2]]; k = sorted(set(x) & set(y)); m, s = stat([x[i] - y[i] for i in k]); b = (stat([x[i] for i in k])[0] + stat([y[i] for i in k])[0]) / 2
        g = 400 / math.log(10) / (b * (1 - b)); print(f"{a[1]} less {a[2]}: {g * m:+.1f} [{g * (m - 1.96 * s):+.1f}, {g * (m + 1.96 * s):+.1f}] on {len(k)} openings"); sys.exit()
    for n, d in sorted(arms(a[0] if a else "", every).items()):
        if len(d) < 5: continue
        m, s = stat(list(d.values())); print(f"{n:44} {el(m):+7.1f} [{el(m - 1.96 * s):+.1f}, {el(m + 1.96 * s):+.1f}]  {2 * len(d)} games")
