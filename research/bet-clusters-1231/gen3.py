"""gen3.py PART PARTS MNODES_ORD: labels for test 3, all by F. A JSON line a source turn: gen.PART.
Turns are taken in the order of turns.tsv, each used by one arm only: 1 in 3 'ord', else F's check looks for a mistake (another move at 50,000 nodes, 4 hundredths better by 25,000 nodes after each, 5 by 250,000); 'dis' where F at 5,000 and Rustduck 1.1 at 5,000 differ.
L = [[tag, board after the move, F's value for the side to move there (25,000 nodes), F's best move there, nodes]]"""
import sys, json, os, random, chess, time
from fam import f, v, sensible, around, es, men
a, n, sec = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]); out = f'gen.{a}'; done = set()
if os.path.exists(out): done = {json.loads(l)['i'] for l in open(out) if l.endswith('\n')}
def lab(F, m, tag, N=25000):
    b = chess.Board(F); b.push_uci(m)
    if b.is_game_over(): return []
    x = b.fen(); c, u = f.go(x, N); return [[tag, x, c, u, N]]
t0 = time.time()
with open(out, 'a', buffering=1) as h:
    for i, l in enumerate(open('turns.tsv')):
        if i % n != a or i in done: continue
        if time.time() - t0 > sec: break
        o, g, ply, prev, F = l.rstrip('\n').split('\t'); rnd = random.Random(i); c, m = f.go(F, 5000); r = {'i': i, 'o': o, 'g': g, 'fen': F, 'm': m, 'L': []}
        if not .05 < es(c) < .95: continue
        if i // n % 3 == 0:
            S = [x for x in sensible(F) if x != m]; r['arm'] = 'ord'; r['L'] = lab(F, m, 'ord') + (lab(F, rnd.choice(S), 'ord') if S else [])
        else:
            f.n = 0; u = v.go(F, 5000)[1]; r['arm'] = 'chk'; c50, b = f.go(F, 50000); r['b'] = b; r['c50'] = c50
            if u != m: r['L'] += lab(F, m, 'dis') + lab(F, u, 'dis')
            if b != m:
                x = lab(F, m, 'c25'); y = lab(F, b, 'c25')
                if x and y and es(-y[0][2]) - es(-x[0][2]) >= .04:
                    x = lab(F, m, 'sgl', 250000); y = lab(F, b, 'sgl', 250000)
                    r['d'] = d = round(es(-y[0][2]) - es(-x[0][2]), 4)
                    if d >= .05:
                        r['L'] += x + y; q = {'fens': [prev, F], 'own': [1]}; f.n = 0
                        for kind, G in around(q, 1, rnd, short=True):
                            B = chess.Board(G); W = [lab(G, z, 'fam') if chess.Move.from_uci(z) in B.legal_moves else [] for z in (m, b)]
                            if W[0] and W[1]: e = round(es(-W[1][0][2]) - es(-W[0][0][2]), 4); r['L'] += [[*q2, kind, e] for w in W for q2 in w]
                        r['nfam'] = f.n
        h.write(json.dumps(r) + '\n')
