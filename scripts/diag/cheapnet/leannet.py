#!/usr/bin/env python3
"""Two nets with the same values, to time `--rel-lean` on the same search tree without training a net:
leannet.py NET.bin REL.bin LEAN.bin FULL.bin

LEAN has the flag of a --rel-lean net. In FULL the rows LEAN never uses are zero, and of a pair of pieces that attack one
another both rows are half of LEAN's one. Joined files (net, then rows), for `make EVALFILE=`. Made from a net trained
with all relations, whose rows of a pair are equal, so the values are those without the relations left out.
"""
import struct
import sys
import zlib

import numpy as np

net, r = open(sys.argv[1], "rb").read(), open(sys.argv[2], "rb").read()
cols = r[6] | r[7] << 8
rows = np.frombuffer(r, np.int8, -1, 16).reshape(-1, cols).astype(np.int16)


def reach(k, s):
    out = []
    for t in range(64):
        df, dr = t % 8 - s % 8, t // 8 - s // 8
        af, ar = abs(df), abs(dr)
        diag, line, inner = af == ar and af > 0, (af == 0) != (ar == 0), 0 < s // 8 < 7
        if (af == 1 and dr == 1 and inner, af * ar == 2, diag, line, diag or line, (diag or line) and max(af, ar) == 1, af == 1 and dr == -1 and inner)[k]:
            out.append(t)
    return out


REACH, BASE, n = {}, {}, 0
for c in (0, 1):
    for k in range(6):
        for s in range(64):
            REACH[c, k, s] = reach(6 if c and k == 0 else k, s)
            BASE[c, k, s] = n
            n += len(REACH[c, k, s])
assert n * 10 == len(rows)


def row(x, y):
    return (BASE[x] + REACH[x].index(y[2])) * 10 + y[0] * 5 + y[1]


def counts(x, y):
    return x[0] != y[0] or x[1] != 1 and (x[1] == 5 or y[1] < 3)


lean, full, pairs = rows.copy(), rows.copy(), 0
for x, squares in REACH.items():
    for v in squares:
        for y in ((c, k, v) for c in (0, 1) for k in range(5)):
            if y not in REACH or y[1] == 0 and not 0 < v // 8 < 7:
                continue
            i = row(x, y)
            if not counts(x, y):
                lean[i] = full[i] = 0
            elif x[1] != 5 and x[2] in REACH[y] and counts(y, x):
                j = row(y, x)
                assert (rows[i] == rows[j]).all()
                half = np.clip(rows[i], -63, 63)
                # As the trainer leaves them: only the row of the lower square is filled; the engine copies it to the other.
                full[i], lean[i], pairs = half, 2 * half if x[2] < v else 0, pairs + 1
print(f"{pairs // 2} pairs")
for path, a, flag in ((sys.argv[3], lean, 1), (sys.argv[4], full, 0)):
    body = a.astype(np.int8).tobytes()
    open(path, "wb").write(net + r[:5] + bytes([flag]) + r[6:12] + struct.pack("<I", zlib.adler32(body, zlib.adler32(net))) + body)
