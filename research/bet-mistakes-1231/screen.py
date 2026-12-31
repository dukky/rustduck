"""screen.py PART PARTS: step 1. JSON a line: id, m/p/o = [cp, move, line] at the root, k = {move: [plenty, obsidian]} our side's cp. Resumes."""
import sys, json, os
from eng import E
a, n = int(sys.argv[1]), int(sys.argv[2]); out = f's1.{a}'; done = {json.loads(l)['id'] for l in open(out)} if os.path.exists(out) else set()
m, p, o = E('m'), E('p'), E('o')
with open(out, 'a', buffering=1) as f:
    for l in open('pos.tsv'):
        w = l.rstrip('\n').split('\t'); i = int(w[0]); fen = w[9]
        if i % n != a or i in done: continue
        r = {'id': i, 'm': m.val(fen, 250000), 'p': p.val(fen, 200000), 'o': o.val(fen, 200000)}; ms = {r[k][1] for k in 'mpo'}
        r['k'] = {x: [p.val(fen, 200000, x)[0], o.val(fen, 200000, x)[0]] for x in sorted(ms)} if len(ms) > 1 else {}
        f.write(json.dumps(r) + '\n')
