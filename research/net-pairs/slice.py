"""slice.py FILE.rfp N > out: N chunks spread evenly over a packed file (chunks end at a game's end), for training. Leaves out the chunks that the held-out
set H of cheap-inputs came from (`slice.py FILE M 1 1` there: M = 412 for T80, 133 for ci9, 226 for local) and two to each side. Reads only what it prints."""
import os, struct, sys
path, n = sys.argv[1], int(sys.argv[2]); m = 412 if '/t80/' in path else 133 if '/ci9/' in path else 226
f = open(path, 'rb', buffering=0); assert f.read(8) == b'RFPACK1\0'
size, at, chunks = os.path.getsize(path), 8, []
while at < size:
    f.seek(at); h = f.read(20); assert h[:4] == b'RFCK', at
    k, pay = struct.unpack_from('<II', h, 4); chunks.append((at, 20 + pay, k)); at += 20 + pay
held = [int(i * (len(chunks) / m)) + 1 + 1 for i in range(m)][::100]; shut = {h + d for h in held for d in range(-2, 3)}
free = [i for i in range(len(chunks)) if i not in shut]; n = min(n, len(free)); pick = [free[int(i * len(free) / n)] for i in range(n)]
out = sys.stdout.buffer; out.write(b'RFPACK1\0')
for i in pick: f.seek(chunks[i][0]); out.write(f.read(chunks[i][1]))
print(os.path.basename(path), len(chunks), 'chunks, every', round(len(free) / n, 3), 'th:', n, ',', sum(chunks[i][2] for i in pick), 'positions,', sum(chunks[i][1] for i in pick), 'bytes, left out', sorted(shut & set(range(len(chunks)))), file=sys.stderr)
