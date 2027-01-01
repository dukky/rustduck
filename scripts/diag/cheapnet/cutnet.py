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

H, KB, INPUTS, BUCKETS, H1, HEADER = 1024, 64, 768, 8, 16, 8
net, rel, w, narrow, wide = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5]
b, r = open(net, "rb").read(), open(rel, "rb").read()
assert b[:4] == b"RDN8" and r[:4] == b"RDRL" and w % 64 == 0 and w // 2 >= r[6] + 256 * r[7] >> 1


def halves(at, rows, size, zeros):
    """`rows` rows of two halves of H / 2 values of `size` bytes: the first w / 2 of each half, and zeros for the others."""
    half, keep = H // 2 * size, w // 2 * size
    pad = bytes(half - keep if zeros else 0)
    return b"".join(b[o : o + keep] + pad for o in range(at, at + rows * 2 * half, half)), at + rows * 2 * half


def cut(zeros):
    out, at = [b[:HEADER]], HEADER
    for rows, size in ((KB * INPUTS, 1), (1, 2), (2 * BUCKETS, 2)):   # feature rows, their bias, output weights
        part, at = halves(at, rows, size, zeros)
        out.append(part)
    out.append(b[at : at + 2 * BUCKETS])   # output bias
    at += 2 * BUCKETS
    rest = 2 * (H1 + 32 * H1 + 32 + 32 + 1)
    for _ in range(BUCKETS):
        part, at = halves(at, H1, 2, zeros)
        out += [part, b[at : at + rest]]
        at += rest
    assert at == len(b)
    return b"".join(out)


def write(path, body):
    rows = r[16:]
    open(path, "wb").write(body + r[:12] + struct.pack("<I", zlib.adler32(rows, zlib.adler32(body))) + rows)


write(narrow, cut(False))
write(wide, cut(True))
