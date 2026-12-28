#!/usr/bin/env python3
"""Three quiet positions of every Lc0 game for the judges. make_t80j.py T80.tsv.gz STATIC_DIR OUT.jsonl.gz (id = line number)"""
import gzip, json, os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from an_static import load
pos = [l.split("\t") for l in gzip.open(sys.argv[1], "rt").read().splitlines()]
by = {}
for i, l in enumerate(load(sys.argv[2], "t80", "quiet")):
    if l.split()[1:] == ["0", "0"]: by.setdefault(pos[i][0], []).append(i)
rng = random.Random(1230); n = 0
with gzip.open(sys.argv[3], "wt") as o:
    for g, v in by.items():
        for i in rng.sample(v, min(3, len(v))):
            o.write(json.dumps(dict(id=str(i), fen=pos[i][1], mv=[])) + "\n"); n += 1
print(n)
