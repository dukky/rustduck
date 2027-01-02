"""turnover.py OUT, on the server: changes an evaluation of every pair of men in our own search: an engine built with AP_COUNT=1 searches 100,000 nodes from each of 600
positions drawn from data/donor.bin (training slices, never a held-out set), four processes. OUT: evaluations, rebuilds (u64), then changes and active cases by pair (u32)."""
import array, os, random, struct, subprocess, sys
b = open('data/donor.bin', 'rb').read(); r = random.Random(77); fens = []
for i in r.sample(range(len(b) // 32), 600):
    x = b[32 * i:32 * i + 32]; occ = int.from_bytes(x[:8], 'little'); sq = ['1'] * 64; n = 0
    for s in range(64):
        if occ >> s & 1: k = x[8 + n // 2] >> 4 * (n & 1) & 15; sq[s] = ('PNBRQK' if k < 8 else 'pnbrqk')[k & 7]; n += 1
    f = '/'.join(''.join(sq[8 * y:8 * y + 8]) for y in range(7, -1, -1))
    for k in range(8, 0, -1): f = f.replace('1' * k, str(k))
    fens.append(f"{f} {'b' if x[27] else 'w'} - - 0 1")
ps = []
for t in range(4):
    p = subprocess.Popen(['./rd-count'], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=dict(os.environ, AP_COUNT_FILE=f'count.{t}'))
    ps.append((p, ''.join(f'position fen {f}\ngo nodes 100000\n' for f in fens[t::4])))
import threading
def drive(p, text):
    p.stdin.write('setoption name Hash value 64\n'); p.stdin.flush()
    for l in text.splitlines(True):
        p.stdin.write(l); p.stdin.flush()
        if l.startswith('go'):
            while not p.stdout.readline().startswith('bestmove'): pass
    p.stdin.write('quit\n'); p.stdin.flush(); p.wait()
ts = [threading.Thread(target=drive, args=a) for a in ps]; [t.start() for t in ts]; [t.join() for t in ts]
e = q = 0; v = None
for t in range(4):
    b = open(f'count.{t}', 'rb').read(); m, w = struct.unpack('<QQ', b[:16]); e += m; q += w; u = array.array('I', b[16:]); v = u if v is None else array.array('I', (x + y for x, y in zip(v, u))); os.unlink(f'count.{t}')
open(sys.argv[1], 'wb').write(struct.pack('<QQ', e, q) + v.tobytes()); P = 768 * 767 // 2
for n, u in (('pairs of men', v[:2 * P]), ('attack relations', v[2 * P:])): print(n, e, 'evaluations, rebuilt', q / e, 'changed', sum(u[::2]) / e, 'active', sum(u[1::2]) / e, 'seen', sum(x > 0 for x in u[1::2]))
