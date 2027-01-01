# val_sample.py VAL.bin OUTDIR: every tenth held-out record as val.fen, with its score, result and men in val.lab.
import struct, sys
b = open(sys.argv[1], 'rb').read()
fo, t = open(sys.argv[2] + '/val.fen', 'w'), open(sys.argv[2] + '/val.lab', 'wb')
for i in range(0, len(b) // 32, 10):
    r = b[32 * i:32 * i + 32]
    occ, sq, k = int.from_bytes(r[:8], 'little'), ['1'] * 64, 0
    while occ:
        s = (occ & -occ).bit_length() - 1
        occ &= occ - 1
        nib = r[8 + k // 2] >> (4 * (k & 1)) & 15
        k += 1
        sq[s] = 'PNBRQK'[nib & 7] if nib < 8 else 'pnbrqk'[nib & 7]
    f = '/'.join(''.join(sq[8 * y:8 * y + 8]) for y in range(7, -1, -1))
    for n in range(8, 1, -1):
        f = f.replace('1' * n, str(n))
    sc, w = struct.unpack('<h', r[24:26])[0], r[26] / 2
    if r[27]:
        sc, w = -sc, 1 - w
    fo.write(f + (' b' if r[27] else ' w') + ' - - 0 1\n')
    t.write(struct.pack('<hfB', sc, w, k))
