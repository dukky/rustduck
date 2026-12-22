#!/usr/bin/env python3
"""Shape study: resize the shipped net (RDN8, kb16m-s4 H1536) to another width / band count / L1 width.
Speed probes only (weights of a subset or a repeat of the real neurons), except `--drop`, a real pruned net.
mknet.py SRC LAYOUT_RS OUT --h 1024 --experts 6 --h1 32 [--drop FILE: 4-pair chunks (engine order) to remove]"""
import argparse, array, re
ap = argparse.ArgumentParser()
ap.add_argument("src"); ap.add_argument("layout"); ap.add_argument("out")
ap.add_argument("--h", type=int, default=1536); ap.add_argument("--experts", type=int, default=4)
ap.add_argument("--h1", type=int, default=32); ap.add_argument("--drop")
ap.add_argument("--h2", type=int, default=32)
ap.add_argument("--bias", type=int, default=0, help="add to every FT bias: a lower bias makes fewer inputs of the head active, at no other cost")
a = ap.parse_args()
H, HALF, B, KB = 1536, 768, 8, 64
order = [int(x) for x in re.findall(r"\d+", re.search(r"ORDER: \[usize; 768\] = \[(.*?)\]", open(a.layout).read(), re.S).group(1))]
data = open(a.src, "rb").read()
assert data[:4] == b"RDN8"
nft = KB * 768 * H
ft, tail = data[8:8 + nft], array.array("h", data[8 + nft:])
C, want = HALF // 4, a.h // 8
if a.drop:
    gone = set(map(int, open(a.drop).read().split())); ch = [c for c in range(C) if c not in gone]
    assert len(ch) == want, len(ch)
elif want <= C:
    ch = [i * C // want for i in range(want)]
else:
    ch = sorted(list(range(C)) + [i * C // (want - C) for i in range(want - C)])
mult = {c: ch.count(c) for c in set(ch)}
idx = [order[4 * c + j] for c in ch for j in range(4)]       # new pair -> old pair
div = [mult[c] for c in ch for _ in range(4)]
full, fdiv = idx + [i + HALF for i in idx], div + div
get = __import__("operator").itemgetter(*full)
rows = [bytes(get(ft[r * H:(r + 1) * H])) for r in range(KB * 768)]
srcband = {4: [0, 1, 2, 3], 6: [0, 1, 1, 2, 2, 3], 8: [0, 0, 1, 1, 2, 2, 3, 3], 2: [1, 3], 1: [3]}[a.experts]
out = bytearray(data[:8])
span = 16 * 768
for b in srcband:
    out += b"".join(rows[b * span:(b + 1) * span])
t = array.array("h"); p = 0
def take(n):
    global p
    p += n
    return tail[p - n:p]
half = lambda v: array.array("h", [int(x / d) for x, d in zip(get(v), fdiv)])
t.extend([x + a.bias for x in get(take(H))])
for _ in range(2 * B): t.extend(half(take(H)))
t.extend(take(B))
for _ in range(B if a.h1 else 0):                             # --h1 0: plain single output layer
    for k in range(32):
        r = take(H)
        if k < a.h1: t.extend(half(r))
    b1 = take(32); t.extend(b1[:a.h1])
    for m in range(32):
        w = take(32)
        if m < a.h2: t.extend(w[:a.h1])
    t.extend(take(32)[:a.h2]); t.extend(take(32)[:a.h2]); t.extend(take(1))
assert p == len(tail) or not a.h1
open(a.out, "wb").write(bytes(out) + t.tobytes())
print(a.out, len(out) + 2 * len(t))
