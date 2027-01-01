"""slice.py LOG RATE END FILE.rfp N > out: N chunks spread evenly over a packed file (chunks end at a game's end), for training. Leaves out the chunks that the
held-out set H of cheap-inputs came from (`slice.py FILE M 1 1` there: M = 412 for T80, 133 for ci9, 226 for local) and two to each side. Reads only what it prints,
at 8 MB a second at most. Ends by itself, code 3, at the first progress line of the trainer's LOG below 85% of RATE (million positions a second), at any error there,
if LOG is silent for 150 seconds, or at the time END (seconds since 1970)."""
import os, re, struct, sys, time
log, rate, end, path, n = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]), sys.argv[4], int(sys.argv[5])
born = time.time(); looked = 0; before = os.path.getsize(log)
def guard():
    global looked
    now = time.time()
    if now > end: sys.exit(say('time is up'))
    if now - looked < 2: return
    looked = now
    if now - os.path.getmtime(log) > 150: sys.exit(say('the log is silent'))
    with open(log, errors='replace') as f: f.seek(max(0, before - 300) if before else 0); t = f.read()
    if re.search(r'error|panic|FAILED', t, re.I): sys.exit(say('an error in the log'))
    r = re.findall(r'([0-9.]+)M pos/s \(last', t)
    if r and float(r[-1]) < 0.85 * rate: sys.exit(say(f'card at {r[-1]}'))
def say(x): print('STOPPED:', x, file=sys.stderr, flush=True); return 3
guard()
m = 412 if '/t80/' in path else 133 if '/ci9/' in path else 226
f = open(path, 'rb', buffering=0); assert f.read(8) == b'RFPACK1\0'
size, at, chunks = os.path.getsize(path), 8, []
while at < size:
    f.seek(at); h = f.read(20); assert h[:4] == b'RFCK', at
    k, pay = struct.unpack_from('<II', h, 4); chunks.append((at, 20 + pay, k)); at += 20 + pay
    if len(chunks) % 50 == 0: time.sleep(0.005); guard()
held = [int(i * (len(chunks) / m)) + 1 + 1 for i in range(m)][::100]; shut = {h + d for h in held for d in range(-2, 3)}
free = [i for i in range(len(chunks)) if i not in shut]; n = min(n, len(free)); pick = [free[int(i * len(free) / n)] for i in range(n)]
out = sys.stdout.buffer; out.write(b'RFPACK1\0'); t0 = time.time(); sent = 0
for i in pick:
    f.seek(chunks[i][0]); out.write(f.read(chunks[i][1])); sent += chunks[i][1]; guard()
    time.sleep(max(0, t0 + sent / 8e6 - time.time()))
out.flush()
print(os.path.basename(path), len(chunks), 'chunks, every', round(len(free) / n, 3), 'th:', n, ',', sum(chunks[i][2] for i in pick), 'positions,', sent, 'bytes, left out', sorted(shut & set(range(len(chunks)))), file=sys.stderr)
