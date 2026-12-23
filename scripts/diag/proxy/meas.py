"""Candidate and base search the same positions in turn on one core.
meas.py <seqs> <part 0-3> <nodes> <seconds> <hash> <out> <patch:cand:base> ...
Sequences are visited in one shuffled order and patches take turns, so a time-out costs every patch the same positions.
Tables are cleared at the start of each three-move sequence only, as within a game."""
import json, sys, time, gzip, random
from engine import E
f, part, nodes, secs, hsh, out = sys.argv[1], int(sys.argv[2]), sys.argv[3], float(sys.argv[4]), sys.argv[5], sys.argv[6]
T0 = time.time(); Q = [json.loads(l) for l in open(f)]
idx = list(range(len(Q))); random.Random(7).shuffle(idx); idx = [k for n, k in enumerate(idx) if n % 4 == part]
P = []
for a in sys.argv[7:]:
    i, c, b = a.split(':'); P.append((int(i), [E([x], {'Hash': hsh}) for x in (c, b)]))
with gzip.open(out, 'wt') as o:
    done = 0
    for n, k in enumerate(idx):
        if time.time() - T0 > secs: break
        q = Q[k]; mv = q['m'].split()
        for pi, (i, es) in enumerate(P):
            r = [[], []]
            for e in ((0, 1) if (n + pi) % 2 else (1, 0)):
                es[e].new()
                for j in range(3):
                    bm, ms, it = es[e].go(q['f'], ' '.join(mv[:q['s'] + 2 * j]), f'nodes {nodes}')
                    r[e].append([bm, round(ms, 1), it])
            o.write(json.dumps([i, k, r[0], r[1]], separators=(',', ':')) + '\n')
        done = n + 1
print('part', part, 'sequences', done, 'of', len(idx), 'seconds', round(time.time() - T0))
