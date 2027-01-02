"""oct.py OUT: 32 whole chunks at random from the first 6,000 of October 2023 (drive E, only read), as a packed file: a yardstick beside the unseen months as March 2024 is beside the read ones."""
import os, random, struct, sys, zlib
f = os.open("/mnt/e/rustfish-t80/t80-2023-10-oct.rfp", os.O_RDONLY)
assert os.pread(f, 8, 0) == b"RFPACK1\0"
at, ch = 8, []
while len(ch) < 6000:
    h = os.pread(f, 20, at); assert h[:4] == b"RFCK"
    n, l, crc = struct.unpack("<III", h[4:16]); ch.append((at, 20 + l, n, crc)); at += 20 + l
pick = sorted(random.Random("unseen-0102 october").sample(range(6000), 32))
with open(sys.argv[1], "wb") as o:
    o.write(b"RFPACK1\0")
    for i in pick:
        b = os.pread(f, ch[i][1], ch[i][0]); assert zlib.crc32(b[20:]) == ch[i][3]; o.write(b)
print(sum(ch[i][2] for i in pick), "positions, chunks", pick)
