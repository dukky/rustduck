"""whole.py FILE.rfp: cuts a packed file whose copy was broken off after its last whole chunk."""
import os, struct, sys
f = open(sys.argv[1], 'r+b'); size = os.path.getsize(sys.argv[1]); assert f.read(8) == b'RFPACK1\0'; at = 8; n = k = 0
while at + 20 <= size:
    f.seek(at); h = f.read(20); assert h[:4] == b'RFCK'; m, pay = struct.unpack_from('<II', h, 4)
    if at + 20 + pay > size: break
    at += 20 + pay; n += m; k += 1
f.truncate(at); print(k, 'chunks', n, 'positions', at, 'bytes of', size)
