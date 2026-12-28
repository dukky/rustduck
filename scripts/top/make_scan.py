#!/usr/bin/env python3
"""make_scan.py GAMES.jsonl.gz SEL.jsonl.gz SCAN.jsonl.gz: 120 opening pairs of each match at 25k and 500k nodes, every position."""
import collections, gzip, json, random, sys
rng = random.Random(1228)
by = collections.defaultdict(lambda: collections.defaultdict(list))
for l in gzip.open(sys.argv[1], "rt"):
    g = json.loads(l)
    if g["tag"].endswith(("-25k", "-500k")): by[g["tag"]][g["rnd"]].append(g)
n = k = 0
with gzip.open(sys.argv[2], "wt") as s, gzip.open(sys.argv[3], "wt") as o:
    for tag in sorted(by):
        pairs = sorted(r for r, v in by[tag].items() if len(v) == 2 and v[0]["fen"] == v[1]["fen"])
        for r in rng.sample(pairs, 120):
            for g in by[tag][r]:
                s.write(json.dumps(g) + "\n"); k += 1
                mv = [m[0] for m in g["mv"]]
                for i in range(len(mv) + 1):
                    o.write(json.dumps(dict(id=f"{tag}|{g['id']}|{i}", fen=g["fen"], mv=mv[:i])) + "\n"); n += 1
print(k, "games", n, "positions")
