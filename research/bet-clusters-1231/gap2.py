"""gap2.py PART PARTS: F, 25,000 nodes after m and after b, at every neighbour of a seed where both are judged: gap.PART"""
import sys, json, glob
from eng import *
a, n = map(int, sys.argv[1:]); f = E('f'); J = []
for x in sorted(glob.glob('fam.[0-9]')):
    for l in open(x):
        q = json.loads(l)['seed']
        for i, z in enumerate([q['base']] + q['nb']):
            if q['m'] in z['j'] and q['b'] in z['j']: J.append((q['id'], i, z['fen'], q['m'], q['b']))
with open(f'gap.{a}', 'w') as h:
    for i, k, F, m, b in J[a::n]: print(i, k, f.go(F, 25000, m)[0], f.go(F, 25000, b)[0], file=h)
