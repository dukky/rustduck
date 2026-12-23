"""Stockfish 19 (black box) scores the six best moves of each position: label.py <seqs> <part> <parts> <sf> <nodes> <out>"""
import json, sys
from engine import E
f, part, parts, sf, nodes, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], sys.argv[5], sys.argv[6]
S = E([sf], {'Hash': 64, 'UCI_ShowWDL': 'true', 'MultiPV': 6})
with open(out, 'w') as o:
    for k, l in enumerate(open(f)):
        if k % parts != part: continue
        q = json.loads(l); mv = q['m'].split()
        for j in range(3):
            S.new(); _, _, it = S.go(q['f'], ' '.join(mv[:q['s'] + 2 * j]), f'nodes {nodes}')
            d = {}
            for x in it: d[x[6]] = x          # last line for each multipv slot
            o.write(json.dumps([k, j, {x[4]: [x[1], x[5], x[0]] for x in d.values()}]) + '\n'); o.flush()
