#!/usr/bin/env python3
"""Two nets with the same values, to time a narrower net on the same search tree without training one:
cutnet.py NET.bin REL.bin WIDTH NARROW.bin WIDE.bin

NET is a compact 1,024-wide net (8 king blocks x 8 bands), REL its relation rows. NARROW keeps the first WIDTH / 2 columns
of both halves; WIDE has as many columns as before, those left out all zero, so their products are zero. Both are joined
files (net, then rows), for `make EVALFILE=`. The values are poor, but the same in both, and so is the tree. WIDE is a
little cheaper than a real net of that width: the layer behind skips groups of zeros.
"""
import struct
import sys
import zlib

import numpy as np

H, KB, INPUTS, BUCKETS, H1, HEADER = 1024, 64, 768, 8, 16, 8
net, rel, w, narrow, wide = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5]
b, r = open(net, "rb").read(), open(rel, "rb").read()
assert b[:4] == b"RDN8" and r[:4] == b"RDRL" and w % 64 == 0 and w // 2 >= r[6] + 256 * r[7] >> 1
n = KB * INPUTS * H
ft = np.frombuffer(b, np.int8, n, HEADER).reshape(-1, 2, H // 2)
rest = np.frombuffer(b, "<i2", -1, HEADER + n)
bias, out, out_b, head = np.split(rest, [H, H + BUCKETS * 2 * H, H + BUCKETS * 2 * H + BUCKETS])
bias, out, head = bias.reshape(2, H // 2), out.reshape(-1, 2, H // 2), head.reshape(BUCKETS, -1)
k = w // 2


def write(path, *parts):
    body = b[:HEADER] + b"".join(p.tobytes() for p in parts)
    rows = r[16:]
    open(path, "wb").write(body + r[:12] + struct.pack("<I", zlib.adler32(rows, zlib.adler32(body))) + rows)


l1 = head[:, : H1 * H].reshape(BUCKETS, H1 * 2, H // 2)
write(narrow, ft[:, :, :k], bias[:, :k], out[:, :, :k], out_b, np.concatenate([l1[:, :, :k].reshape(BUCKETS, -1), head[:, H1 * H :]], 1))
ft, bias = ft.copy(), bias.copy()
ft[:, :, k:], bias[:, k:] = 0, 0
write(wide, ft, bias, out, out_b, head)
