#!/usr/bin/env python3
"""Shape study: drop the least-used neuron pairs of the shipped net (no retraining).
prune.py SRC LAYOUT_RS STATS OUT --drop N [--k K] [--random SEED]  -> plain i16 file for the trainer's eval, H = 1536 - 2N.
STATS: TAPE_MODE=stat dump (engine pair order: n, active, sum lin, sum lin^2, sum dz1^2). Importance = var(lin cp) + K^2 mean(dz1^2)."""
import argparse, array, operator, random, re
ap = argparse.ArgumentParser()
for x in ("src", "layout", "stats", "out"): ap.add_argument(x)
ap.add_argument("--drop", type=int, default=128); ap.add_argument("--k", type=float, default=150); ap.add_argument("--random", type=int)
a = ap.parse_args()
H, HALF, B, KB = 1536, 768, 8, 64
order = [int(x) for x in re.findall(r"\d+", re.search(r"ORDER: \[usize; 768\] = \[(.*?)\]", open(a.layout).read(), re.S).group(1))]
st = [list(map(float, l.split())) for l in open(a.stats)]
imp = [l2 / n - (l / n) ** 2 + a.k ** 2 * dz / n for n, on, l, l2, dz in st]
rank = sorted(range(HALF), key=imp.__getitem__)
if a.random is not None: random.Random(a.random).shuffle(rank)
gone = set(rank[:a.drop])
idx = sorted(order[p] for p in range(HALF) if p not in gone)
get = operator.itemgetter(*idx, *[i + HALF for i in idx])
mean = sum(st[p][2] / st[p][0] for p in gone)                 # net cp lost on average: goes into the output bias
data = open(a.src, "rb").read(); nft = KB * 768 * H
assert data[:4] == b"RDN8"
sh = data[4]; ft = array.array("b", data[8:8 + nft]); tail = array.array("h", data[8 + nft:])
f = open(a.out, "wb")
for r in range(KB * 768):
    f.write(array.array("h", [v << sh for v in get(ft[r * H:(r + 1) * H])]).tobytes())
p = 0; t = array.array("h")
def take(n):
    global p
    p += n
    return tail[p - n:p]
for _ in range(1 + 2 * B): t.extend(get(take(H)))
t.extend([v + round(mean / 400 * 255 * 64) for v in take(B)])
for _ in range(B):
    for _ in range(32): t.extend(get(take(H)))
    t.extend(take(32 + 32 * 32 + 32 + 32 + 1))
assert p == len(tail)
f.write(t.tobytes()); f.close()
print(a.out, "H", 2 * len(idx), "mean moved to bias %.1f net cp" % mean)
