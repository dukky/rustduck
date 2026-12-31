"""chance.py: is the chance control strong? 200,000 and 300,000 nodes on every mistake: how often the same bad move, by loss; against 1M and 4M."""
import sys
from multiprocessing import Pool
from load import *
from eng import E
C = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('misjudged.tsv')}; I = [i for i in C if C[i][1] != 'judges take it back']
def f(a):
    m = E('m'); return [(i, m.val(POS[i][9], 200000)[1], m.val(POS[i][9], 300000)[1]) for i in I[a::4]]
if __name__ == '__main__':
    with Pool(4) as P: R = [x for y_ in P.map(f, range(4)) for x in y_]
    W = {i: w[idx[i]] * float(C[i][3]) for i in I}; T = sum(W.values()); s = lambda g: 100 * sum(W[i] for i in W if g(i)) / T; a = {i: (p, q) for i, p, q in R}
    print('same bad move, % of the loss: other hash', round(s(lambda i: S2[i]['noise'][1] == S2[i]['m'])), '| 200k', round(s(lambda i: a[i][0] == S2[i]['m'])), '| 300k', round(s(lambda i: a[i][1] == S2[i]['m'])), '| 1M', round(s(lambda i: S2[i]['m1'][1] == S2[i]['m'])), '| 4M', round(s(lambda i: S2[i]['m4'][1] == S2[i]['m'])))
    print('plays the better move: other hash', round(s(lambda i: S2[i]['noise'][1] == S2[i]['b'])), '| 200k', round(s(lambda i: a[i][0] == S2[i]['b'])), '| 300k', round(s(lambda i: a[i][1] == S2[i]['b'])), '| 1M', round(s(lambda i: S2[i]['m1'][1] == S2[i]['b'])), '| 4M', round(s(lambda i: S2[i]['m4'][1] == S2[i]['b'])))
