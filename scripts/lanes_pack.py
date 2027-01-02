#!/usr/bin/env python3
"""Appends the block of plain extra lanes (src/lanes.rs, docs/lanes.md) to a net file.

    lanes_pack.py NET TREE OUT [--rel ROWS] [--zero-u]

NET: a net file; with --rel, the rows of relations (net/rel.bin) are put behind it first, as the joined form that
`make EVALFILE=` takes. TREE: the trainer's `<net>.tree` of `--tree lanes --tree-width 128 --tree-into head` (32-bit floats:
rows 768 x 256, bias 256, U 8 x 2 x 128 x 16). --zero-u: weights into the head of zero, so that values, and with them the
search tree, stay those of the net without lanes (for timing).
"""
import argparse
import array
import struct
import sys
import zlib

C, MEN, OUT, BUCKETS = 128, 768, 16, 8
ONE, U = 512, 8192


def block(tree, zero_u=False, width=C):
    f = array.array("f")
    f.frombytes(tree)
    if sys.byteorder == "big":
        f.byteswap()
    rows, bias, head = MEN * 2 * C, 2 * C, BUCKETS * 2 * C * OUT
    if len(f) != rows + bias + head:
        sys.exit(f"not the numbers of plain lanes of width {C} into the head: {len(f)} floats, not {rows + bias + head}")
    rows_, bias_, head_ = f[:rows], f[rows:rows + bias], f[rows + bias:]
    if width < C:
        # For timing only: the first `width` codes of the wider net.
        def cut(x):
            return array.array("f", [v for i in range(0, len(x), 2 * C) for v in x[i:i + width] + x[i + C:i + C + width]])
        rows_, bias_ = cut(rows_), cut(bias_)
        head_ = array.array("f", [v for i in range(0, len(head_), C * OUT) for v in head_[i:i + width * OUT]])
    clipped = 0

    def words(x, scale):
        nonlocal clipped
        out = []
        for v in x:
            w = round(v * scale)
            clipped += not -32767 <= w <= 32767
            out.append(max(-32767, min(32767, w)))
        return out

    head_words = [0] * len(head_) if zero_u else words(head_, U)
    data = array.array("h", words(bias_, ONE) + words(rows_, ONE) + head_words)
    if sys.byteorder == "big":
        data.byteswap()
    data = data.tobytes()
    if clipped:
        sys.exit(f"{clipped} values do not fit 16 bits")
    return struct.pack("<4sBBHII", b"RDLN", 1, 0, width, 0, zlib.adler32(data)) + data


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("net")
    ap.add_argument("tree")
    ap.add_argument("out")
    ap.add_argument("--rel")
    ap.add_argument("--zero-u", action="store_true")
    ap.add_argument("--width", type=int, default=C, choices=[64, C])
    a = ap.parse_args()
    data = open(a.net, "rb").read()
    if a.rel:
        data += open(a.rel, "rb").read()
    with open(a.out, "wb") as f:
        f.write(data + block(open(a.tree, "rb").read(), a.zero_u, a.width))


if __name__ == "__main__":
    main()
