#!/usr/bin/env python3
"""Whole games from the held-out Lc0 file (32-byte records in game order): blocks spread over the file.
sample_t80.py RECORDS OUT.tsv.gz [blocks] [records a block]. Columns: game, FEN, result for the side to move, stored score."""
import gzip, os, struct, sys
src, dst = sys.argv[1:3]
B, P = int(sys.argv[3]) if len(sys.argv) > 3 else 12, int(sys.argv[4]) if len(sys.argv) > 4 else 20000


def fen(r):
    occ, n, rows = struct.unpack_from("<Q", r, 0)[0], 0, [["1"] * 8 for _ in range(8)]
    for sq in range(64):
        if occ >> sq & 1:
            nib = r[8 + n // 2] >> (4 * (n & 1)) & 15
            c = "pnbrqk"[nib & 7]
            rows[sq // 8][sq % 8] = c if nib >> 3 else c.upper()
            n += 1
    s = "/".join("".join(x) for x in rows[::-1])
    for k in range(8, 1, -1):
        s = s.replace("1" * k, str(k))
    return s + (" b" if r[27] == 1 else " w") + " - - 0 1", n


size, gid, npos = os.path.getsize(src) // 32, 0, 0
with open(src, "rb") as f, gzip.open(dst, "wt") as o:
    for blk in range(B):
        f.seek((size - P) * blk // max(1, B - 1) * 32)
        data = f.read(P * 32)
        games, cur, prev = [], [], None
        for i in range(P):
            r = data[i * 32:i * 32 + 32]
            pc = bin(struct.unpack_from("<Q", r, 0)[0]).count("1")
            if prev and (pc > prev[0] or r[26] != prev[1]):
                games.append(cur); cur = []
            cur.append(r); prev = (pc, r[26])
        for g in games[1:]:
            gid += 1
            for r in g:
                res, cp, b = r[26] / 2, struct.unpack_from("<h", r, 24)[0], r[27] == 1
                o.write(f"{gid}\t{fen(r)[0]}\t{1 - res if b else res}\t{-cp if b else cp}\n"); npos += 1
print(gid, "games", npos, "positions")
