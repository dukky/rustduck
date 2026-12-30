"""rules.py POSITIONS OUT RATE PART PARTS: the real decisions of the search at the nodes nodes.py samples (same searches, same rate): 'tree position | = rule ...' lines."""
import sys, subprocess, os
P = [l.rstrip('\n').split(';') for l in open(sys.argv[1])]; out, rate, part, parts = sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
G = open(f'{out}.{part}', 'w')
for tree, uses in (('old', '000000'), ('new', '111111')):
    f = f'{out}-{tree}-{part}.raw'; at = 0
    if os.path.exists(f): os.remove(f)
    p = subprocess.Popen(['./two-l'], stdin=-1, stdout=-1, text=True, env={**os.environ, 'RUSTDUCK_DUMP': f})
    p.stdin.write(f'setoption name Hash value 16\nsetoption name Uses value {uses}\nsetoption name Dump value {rate}\n')
    for q in P:
        if int(q[0]) % parts != part: continue
        p.stdin.write(f'ucinewgame\nposition fen {q[4]}' + (f' moves {q[5]}' if q[5] else '') + '\ngo nodes 100000\n'); p.stdin.flush()
        while not (l := p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('died')
        if os.path.exists(f):
            with open(f) as h: h.seek(at); T = h.readlines(); at = h.tell()
            for l in T: G.write(f'{tree} {q[0]} {l}')
    p.stdin.write('quit\n'); p.stdin.flush(); p.wait(); os.remove(f)
