"""evenly.py FILE.rfp N > out: N chunks spread evenly over a packed file, at 8 MB a second at most."""
import os, struct, sys, time
f = open(sys.argv[1], 'rb', buffering=0); assert f.read(8) == b'RFPACK1\0'; size, at, c = os.path.getsize(sys.argv[1]), 8, []
while at < size: f.seek(at); h = f.read(20); assert h[:4] == b'RFCK'; c.append((at, 20 + struct.unpack_from('<I', h, 8)[0])); at = sum(c[-1])
n = int(sys.argv[2]); out = sys.stdout.buffer; out.write(b'RFPACK1\0'); t = time.time(); s = 0
for i in range(n): a, k = c[int((i + .5) * len(c) / n)]; f.seek(a); out.write(f.read(k)); s += k; time.sleep(max(0, t + s / 8e6 - time.time()))
print(os.path.basename(sys.argv[1]), n, 'of', len(c), 'chunks,', s, 'bytes', file=sys.stderr)
