"""val_tsv.py < val.bin: 32-byte trainer records -> `FEN | score | result | 0 | gid`. A new game starts when the piece
count rises or more than 12 squares change occupancy (records keep game order; some plies are missing)."""
import sys
P = 'pnbrqk'; d = sys.stdin.buffer.read(); g = 0; po = None
for i in range(0, len(d), 32):
    r = d[i:i + 32]; occ = int.from_bytes(r[:8], 'little'); b = [''] * 64; n = 0
    if po is not None and (occ.bit_count() > po.bit_count() or (occ ^ po).bit_count() > 12): g += 1
    po = occ
    for s in range(64):
        if occ >> s & 1:
            c = r[8 + n // 2] >> (4 * (n & 1)) & 15; n += 1; ch = P[c & 7]; b[s] = ch if c & 8 else ch.upper()
    rows = []
    for k in range(7, -1, -1):
        o = ''; e = 0
        for f in range(8):
            c = b[k * 8 + f]
            if c: o += (str(e) if e else '') + c; e = 0
            else: e += 1
        rows.append(o + (str(e) if e else ''))
    print('/'.join(rows), 'b' if r[27] else 'w', '- - 0 1 |', int.from_bytes(r[24:26], 'little', signed=True), '|', r[26], '| 0 |', g)
