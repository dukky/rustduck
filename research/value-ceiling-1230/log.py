"""log.py PART PARTS RATE: logs the two kinds of nodes from searches of 100,000 nodes from the study's positions (fresh tables), one node in RATE; the first visit of a position by a kind counts."""
import sys, subprocess, os
part, parts, rate = map(int, sys.argv[1:4]); P = [l.rstrip('\n').split(';') for l in open('../netgain/pos.txt')]; f = f'raw.{part}'
if os.path.exists(f): os.remove(f)
p = subprocess.Popen(['./eng-log'], stdin=-1, stdout=-1, text=True, env={**os.environ, 'RUSTDUCK_DUMP': f}); p.stdin.write(f'setoption name Hash value 16\nsetoption name AidDump value {rate}\n')
Q = [q for q in P if int(q[0]) % parts == part]
for q in Q:
    p.stdin.write(f'position fen {q[4]}' + (f' moves {q[5]}' if q[5] else '') + '\ngo nodes 100000\n'); p.stdin.flush()
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('died')
    p.stdin.write('ucinewgame\n')
p.stdin.write('quit\n'); p.stdin.flush(); p.wait(); k = 0; seen = set()
with open(f'nodes.{part}', 'w') as G:
    for l in open(f):
        if l[0] == '#': k += 1; seen = set(); continue
        t = (l[0], *l.split(' | ')[1].split(' ', 2)[:2])
        if t not in seen: seen.add(t); G.write(f'{Q[k][0]} {l}')
assert k == len(Q), (k, len(Q))
