"""fen2rec.py < FENs > records: 32-byte records of the trainer without label"""
import sys
for l in sys.stdin:
    b, s = l.split()[:2]; r = bytearray(32); occ = n = 0
    M = {}
    for i, row in enumerate(b.split('/')):
        f = 0
        for c in row:
            if c.isdigit(): f += int(c)
            else: M[(7 - i) * 8 + f] = 'PNBRQK'.index(c.upper()) | (8 if c.islower() else 0); f += 1
    for q in sorted(M): occ |= 1 << q; r[8 + n // 2] |= M[q] << (4 * (n & 1)); n += 1
    r[:8] = occ.to_bytes(8, 'little'); r[26] = 1; r[27] = s == 'b'; sys.stdout.buffer.write(r)
