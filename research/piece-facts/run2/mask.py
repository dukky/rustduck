"""mask.py NET.rel: the exported rows behind the relations': 906 pawn pairs feed the first 64 values of each half of a row, 72 facts of files and 392 of pieces the first 32 of the others. Everything else must be exactly zero,
and so must the rows of facts that cannot happen; those that can must have learned something."""
import array, sys
a = array.array("h"); a.frombytes(open(sys.argv[1], "rb").read()); REL, PAIRS, FILES, PIECES, C = 75040, 906, 72, 392, 512
assert len(a) == (REL + PAIRS + FILES + PIECES) * C, len(a)
p, f = a[REL * C:(REL + PAIRS) * C], a[(REL + PAIRS) * C:]
live = lambda r, i: any(r[i * C + 64:i * C + 256]) and any(r[i * C + 320:i * C + 512])
q = f[FILES * C:]
pairs, files = sum(any(p[r * C:(r + 1) * C]) for r in range(PAIRS)), sum(live(f, r) for r in range(FILES))
# What can happen, by the definition: for each king 0 to 8 squares attacked, 0 to 8 of them uncovered, a queen's reach of at most 27 halved, four checks; a knight reaches at most 8 squares, a bishop 13,
# a rook 14, a queen 27; nothing is less than a pawn.
can = set()
for c in range(2):
    can |= {c * 38 + i for i in (*range(18), *range(18, 32), *range(34, 38))}
    can |= {76 + c * 128 + k * 32 + n for k, top in enumerate((8, 13, 14, 27)) for n in range(top + 1)}
    can |= {332 + c * 30 + i for i in range(30) if i not in (3, 4, 5)}
k = [r for r in range(PIECES) if any(f[(FILES + r) * C:(FILES + r + 1) * C])]
wrong = [sum(1 for i in range(0, len(p), 256) for x in p[i + 64:i + 256] if x), sum(1 for i in range(0, len(f), 256) for x in f[i:i + 64] if x), len([r for r in k if r not in can]), sum(1 for i in range(0, len(q), 256) for x in q[i + 96:i + 256] if x)]
part = [sum(lo <= r < hi for r in k) for lo, hi in ((0, 76), (76, 332), (332, 392))]
print(f"PAIR ROWS with weights: {pairs} of 906, files {files} of 72, PIECE ROWS: kings {part[0]}, mobility {part[1]}, loose {part[2]}, {len(k)} of {len(can)} possible; values where pairs, facts feed nothing: {wrong[0]}, {wrong[1]}; rows that cannot happen: {wrong[2]}; pieces beyond their 32 columns: {wrong[3]}")
sys.exit(pairs < 453 or files < 54 or len(k) < 0.7 * len(can) or any(wrong))
