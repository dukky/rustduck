#!/usr/bin/env python3
"""make_pick.py SEL.jsonl.gz T80.tsv.gz SCANFEN.tsv.gz PICK.jsonl.gz: FEN of every scanned position; 3,000 + 3,000 positions for section 5."""
import collections, gzip, json, os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import Board
rng = random.Random(1229)
cand = collections.defaultdict(list)
with gzip.open(sys.argv[3], "wt") as o:
    for l in gzip.open(sys.argv[1], "rt"):
        g = json.loads(l); b = Board(g["fen"]); mv = [m[0] for m in g["mv"]]
        for i in range(len(mv) + 1):
            o.write(f"{g['tag']}|{g['id']}|{i}\t{b.fen()}\n")
            if i < len(mv):
                if not b.in_check() and len(b.legal() if i % 7 == 0 else [1, 2]) > 1 and i % 7 == 0:
                    cand[g["tag"] + "|" + g["rnd"]].append(dict(id=f"g|{g['tag']}|{g['id']}|{i}", fen=g["fen"], mv=mv[:i], at=b.fen()))
                b.make(b.from_uci(mv[i]))
out = []
keys = sorted(cand)
while len(out) < 3000:
    for k in keys:
        if cand[k] and len(out) < 3000: out.append(cand[k].pop(rng.randrange(len(cand[k]))))
by = collections.defaultdict(list)
for l in gzip.open(sys.argv[2], "rt"):
    g, f, r, c = l.rstrip().split("\t"); by[g].append(f)
n = 0
for g in rng.sample(sorted(by), len(by)):
    for _ in range(5):
        f = rng.choice(by[g]); b = Board(f)
        if not b.in_check() and len(b.legal()) > 1:
            out.append(dict(id=f"t|{g}|{n}", fen=f, mv=[], at=f)); n += 1; break
    if n == 3000: break
with gzip.open(sys.argv[4], "wt") as o:
    for x in out: o.write(json.dumps(x) + "\n")
print(len(out))
