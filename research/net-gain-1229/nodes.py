"""nodes.py POSITIONS OUT RATE PART PARTS: sample of the nodes where the search reads the value, from the trees of the all-old and the all-new engine (100k nodes, fresh tables)."""
import sys, subprocess, os
P = [l.rstrip('\n').split(';') for l in open(sys.argv[1])]; out, rate, part, parts = sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
for tree, uses in (('old', '000000'), ('new', '111111')):
    f = f'{out}-{tree}-{part}.raw'; g = f'{out}-{tree}-{part}.txt'
    if os.path.exists(f): os.remove(f)
    p = subprocess.Popen(['./two-bin'], stdin=-1, stdout=-1, text=True, env={**os.environ, 'RUSTDUCK_DUMP': f}); G = open(g, 'w'); at = 0
    p.stdin.write(f'setoption name Hash value 16\nsetoption name Uses value {uses}\nsetoption name Dump value {rate}\n')
    for q in P:
        if int(q[0]) % parts != part: continue
        p.stdin.write(f'ucinewgame\nposition fen {q[4]}' + (f' moves {q[5]}' if q[5] else '') + '\ngo nodes 100000\n'); p.stdin.flush()
        while not (l := p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('died')
        if os.path.exists(f):
            with open(f) as h: h.seek(at); T = h.readlines(); at = h.tell()
            seen = set()
            for l in T:                      # one visit of each position and kind
                w = l.split(None, 11); k = (w[0] == 'Q', w[11].split(' ', 4)[:2].__str__())
                if k not in seen: seen.add(k); G.write(f'{q[0]} {q[1]} {l}')
    p.stdin.write('quit\n'); p.stdin.flush(); p.wait()
