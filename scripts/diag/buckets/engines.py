#!/usr/bin/env python3
"""engines.py SHARES LAYOUT_FILE NAME (in a scratch copy of main): gives the engine the layout of the file and a net whose blocks all hold the
same rows, the mean of the shipped net's blocks (SHARES: a line `block:share%` from `remap` to one block). Every engine computes the same values."""
import re
import struct
import sys
import zlib

shares = {int(b): float(x) for b, x in re.findall(r"(\d+):([\d.]+)%", open(sys.argv[1]).read())}
name, H, N = sys.argv[3], 1024, 768 * 1024
b = open("net/nnue.orig", "rb").read()
assert b[:4] == b"RDN8"
mean = bytearray(N)
blocks = [b[8 + k * N: 8 + (k + 1) * N] for k in range(64)]
tab = [[(x - 256 if x > 127 else x) * shares.get(k, 0) / sum(shares.values()) for x in range(256)] for k in range(64)]
for row in range(768):
    a, z = row * H, (row + 1) * H
    s = [0.0] * H
    for k in range(64):
        if k in shares:
            t = tab[k]
            s = [u + t[v] for u, v in zip(s, blocks[k][a:z])]
    mean[a:z] = bytes(round(x) & 255 for x in s)
lay = open(sys.argv[2]).read().split()
extra, kb, t = int(lay[0]), int(lay[1]), list(map(int, lay[2:]))
assert extra == 0
src = open("src/nnue.orig").read()
if name == "m1x":
    kb = 1
    src = src.replace("KING_LAYOUT: KingLayout = LAYOUT_KB64_A;", "KING_LAYOUT: KingLayout = LAYOUT_M1;")
elif name == "k16":
    src = src.replace("KING_LAYOUT: KingLayout = LAYOUT_KB64_A;", "KING_LAYOUT: KingLayout = LAYOUT_KB16M;")
else:
    for q, const in ((0, "ROUTE_A_NO_QUEEN"), (1, "ROUTE_A_QUEEN")):
        per = [tuple(t[(q * 41 + m) * 32:][:32]) for m in range(41)]
        kinds = sorted(set(per), key=per.index)
        assert len(kinds) <= 5
        full = [[k[r * 4 + (f if f < 4 else 7 - f)] for r in range(8) for f in range(8)] for k in kinds] + [[0] * 64] * (5 - len(kinds))
        at = src.index(f"const {const}: Route = Route {{")
        end = src.index("\n};", at)
        src = src[:at] + f"const {const}: Route = Route {{ bands: {[kinds.index(p) for p in per]}, blocks: {full}" + src[end:]
open("src/nnue.rs", "w").write(src)
net, r = b[:8] + bytes(mean) * kb + b[8 + 64 * N:], open("net/rel.orig", "rb").read()
open("net/nnue.bin", "wb").write(net)
open("net/rel.bin", "wb").write(r[:12] + struct.pack("<I", zlib.adler32(r[16:], zlib.adler32(net))) + r[16:])
print(name, kb)
