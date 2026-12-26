#!/usr/bin/env python3
"""summary.py blocks.txt...: games, positions, mean nodes and depth, draws and kept share over finished blocks."""
import re, sys
g = p = pl = s = 0
nd = dp = 0.0
wdl = [0, 0, 0]
for f in sys.argv[1:]:
    for l in open(f):
        a = int(re.search(r"games (\d+)/", l)[1]); q = int(re.search(r"positions (\d+)", l)[1])
        y = float(re.search(r"([\d.]+) plies/game", l)[1]) * a
        t = float(re.search(r"\) (\d+)s", l)[1]); w = list(map(int, re.search(r"W/D/L (\d+)/(\d+)/(\d+)", l).groups()))
        n, d = map(float, re.search(r"([\d.]+) nodes/move depth ([\d.]+)", l).groups())
        g += a; p += q; pl += y; s += t; nd += n * y; dp += d * y; wdl = [x + z for x, z in zip(wdl, w)]
print(f"games {g} positions {p} ({p/g:.1f} a game, {pl/g:.1f} plies) nodes/move {nd/pl:.0f} depth {dp/pl:.2f} "
      f"W/D/L {wdl[0]}/{wdl[1]}/{wdl[2]} draws {wdl[1]/g:.2%} running time {s/3600:.1f} h {p/max(s,1)*3600/1e6:.2f}M positions an hour")
