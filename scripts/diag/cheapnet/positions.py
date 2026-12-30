#!/usr/bin/env python3
"""positions.py GAMES.pgn N: random positions from all phases of games, for counts and timings (needs scripts/diag/xray of
branch cheap-trainer-1230 on the path)."""
import sys
import agree

for p in agree.positions(sys.argv[1], int(sys.argv[2])):
    if sum(c.isalpha() for c in p.split()[0]) > 4:
        print(p)
