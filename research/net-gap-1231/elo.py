#!/usr/bin/env python3
"""elo.py [PATTERN]: every arm from its games, 95% by opening pair (normal, from the variance between pairs)."""
import collections, glob, math, re, sys
R = collections.defaultdict(dict)
for f in glob.glob("games/*.pgn"):
    a = re.sub(r"-\d+\.pgn$", "", f[6:])
    if len(sys.argv) > 1 and not re.search(sys.argv[1], a): continue
    w = None
    for l in open(f, errors="replace"):
        if l.startswith("[Round "): rd = l.split('"')[1]
        elif l.startswith("[White "): w = l.split('"')[1]
        elif l.startswith("[FEN "): fen = l.split('"')[1]
        elif l.startswith("[Result "): res = l.split('"')[1]
        elif l.startswith("1.") or l.startswith("[TimeControl") and 0: pass
        if l.startswith("[PlyCount") or l.startswith("[GameEndTime") : pass
        if l == "\n" and w and res != "*":
            p = {"1-0": 1, "0-1": 0, "1/2-1/2": .5}[res]; R[a].setdefault((f, fen), []).append(p if w == "arm" else 1 - p); w = None
el = lambda p: -400 * math.log10(1 / min(max(p, 1e-6), 1 - 1e-6) - 1)
for a, d in sorted(R.items()):
    x = [sum(v) / 2 for v in d.values() if len(v) == 2]; n = len(x)
    if n < 5: continue
    m = sum(x) / n; s = math.sqrt(sum((y - m) ** 2 for y in x) / (n - 1) / n)
    print(f"{a:44} {el(m):+7.1f} [{el(m - 1.96 * s):+.1f}, {el(m + 1.96 * s):+.1f}]  {2 * n} games")
