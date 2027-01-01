#!/usr/bin/env python3
"""Lists of pairs for the engine's chosen pairs (docs/pair-engine-2027-01-01.md), as the trainer writes them: ids as
little-endian u32, rising. Id: 3 * pair_id(a, b) + class; a < b of 768 men (own or enemy * 384 + kind * 64 + square).

  pair_lists.py DIR    writes rand1k rand20k rand100k rand200k, the same as pairs with their twins (twin1k ...), one pawns (906) rel (attack relations, each pair once)
"""
import bisect
import random
import struct
import sys

PAIRS = 768 * 767 // 2


def pair_id(a, b):
    return a * (1535 - a) // 2 + b - a - 1


def reach(kind, c, s):
    f, r, out = s % 8, s // 8, []
    for t in range(64):
        df, dr = t % 8 - f, t // 8 - r
        af, ar = abs(df), abs(dr)
        diag, line = af == ar and af > 0, (af == 0) != (ar == 0)
        if [af == 1 and dr == (-1 if c else 1) and 0 < r < 7, af * ar == 2, diag, line, diag or line, (diag or line) and max(af, ar) == 1][kind]:
            out.append(t)
    return out


def relations():
    ids = set()
    for c in range(2):
        for k in range(6):
            for s in range(64):
                for t in reach(k, c, s):
                    for v in range(10):
                        if v % 5 == 0 and t // 8 in (0, 7):
                            continue
                        a, b = c * 384 + k * 64 + s, v // 5 * 384 + v % 5 * 64 + t
                        ids.add(3 * pair_id(min(a, b), max(a, b)))
    return ids


def pawns():
    """`near` of --pawn-pairs, in every class."""
    ids = set()
    men = [c * 384 + s for c in range(2) for s in range(8, 56)]
    for i, a in enumerate(men):
        for b in men[i + 1 :]:
            sa, sb = a % 64, b % 64
            files, ranks = abs(sa % 8 - sb % 8), sb // 8 - sa // 8
            if files > 1 or sa == sb:
                continue
            if files == 0 or abs(ranks) <= 2 if a // 384 == b // 384 else ranks > 0:
                if a // 384 != b // 384 and ranks <= 0:
                    continue
                ids.add(3 * pair_id(a, b))
    return ids


STARTS = [a * (1535 - a) // 2 for a in range(769)]


def twin(x):
    """The same pair as the other side sees it: colours swapped, the board upside down."""
    q, a = x // 3, bisect.bisect_right(STARTS, x // 3) - 1
    b = a + 1 + q - STARTS[a]
    a, b = ((a ^ 56) + 384) % 768, ((b ^ 56) + 384) % 768
    return 3 * pair_id(min(a, b), max(a, b)) + x % 3


def write(name, ids):
    with open(f"{sys.argv[1]}/{name}.ids", "wb") as f:
        f.write(b"".join(struct.pack("<I", x) for x in sorted(ids)))
    print(name, len(ids))


if __name__ == "__main__":
    for name, n in (("rand1k", 1000), ("rand20k", 20000), ("rand100k", 100000), ("rand200k", 200000)):
        write(name, random.Random(1).sample(range(3 * PAIRS), n))
        some = random.Random(1).sample(range(3 * PAIRS), n // 2)
        write(name.replace("rand", "twin"), {*some, *map(twin, some)})
    write("one", [0])
    near = pawns()
    write("pawns", {i + c for i in near for c in range(3)})
    write("pawnpairs", near)
    write("rel", relations())
