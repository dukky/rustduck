"""testset.py PART PARTS N: untouched rating-game turns (opening lines set aside) judged at 200,000 nodes by both outside engines -> test.PART"""
import sys, json, random, os
from common import *
a, n, N = map(int, sys.argv[1:4]); G = [l.rstrip('\n').split('\t') for l in open('games.t')]; random.Random(5).shuffle(G); out = f'test.{a}'
G = [g for g in G[:int(N * 1.15)] if not chess.Board(g[2]).is_check()][:N]; done = {json.loads(l)['i'] for l in open(out)} if os.path.exists(out) else set(); p, o = E('p', 16), E('o', 16)
with open(out, 'a', buffering=1) as h:
    for i in range(a, len(G), n):
        if i not in done: x, y = p.go(G[i][2], 200000), o.go(G[i][2], 200000); h.write(json.dumps({'i': i, 'g': G[i][0], 'fen': G[i][2], 'p': x[0], 'pb': x[1], 'o': y[0], 'ob': y[1]}) + '\n')
