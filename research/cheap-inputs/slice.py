"""slice.py FILE.rfp N HELD OFFSET > out: N chunks spread evenly over a packed file (chunks end at a game's end).
HELD 0: the training slice; 1: the chunks right after every 100th of these, for the held-out set. Reads only what it prints."""
import os, struct, sys
path, n, held, off = sys.argv[1], int(sys.argv[2]), sys.argv[3] == '1', int(sys.argv[4])
f = open(path, 'rb', buffering=0)
assert f.read(8) == b'RFPACK1\0'
size, at, chunks = os.path.getsize(path), 8, []
while at < size:
    f.seek(at); h = f.read(20)
    assert h[:4] == b'RFCK', at
    m, pay = struct.unpack_from('<II', h, 4)
    chunks.append((at, 20 + pay, m)); at += 20 + pay
step = len(chunks) / n
assert step >= 3, (len(chunks), n)
pick = [int(i * step) + off for i in range(n)]
if held: pick = [i + 1 for i in pick[::100]]
out = sys.stdout.buffer; out.write(b'RFPACK1\0')
for i in pick:
    f.seek(chunks[i][0]); out.write(f.read(chunks[i][1]))
print(os.path.basename(path), len(pick), 'chunks', sum(chunks[i][2] for i in pick), 'positions', file=sys.stderr)
