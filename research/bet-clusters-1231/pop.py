"""pop.py: the two cheap looks (F 5,000, Rustduck 1.1 at 25,000, and 1.1 at 5,000) at the 8,419 sampled turns -> pop.tsv"""
from eng import *
f, v = E('f'), E('v')
with open('pop.tsv', 'w', buffering=1) as h:
    for l in open('mist/pos.tsv'): w = l.rstrip('\n').split('\t'); a, b, c = f.go(w[9], 5000), v.go(w[9], 25000), v.go(w[9], 5000); print(w[0], *a, *b, *c, sep='\t', file=h)
