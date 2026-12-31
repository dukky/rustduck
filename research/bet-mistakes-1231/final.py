"""final.py: loss of step 2 by group, set aside and all turns; what is left at 16 times the nodes; which move was misjudged; busy pieces in the lines after both moves, mistakes against small differences."""
import feats, groups as Gm
from load import *
C = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('misjudged.tsv')}; left = np.array([loss[idx[i]] if i in C and C[i][1][0] in 'ab' else 0. for i in ids])
G = {n: Gm.G[n] for n in ('passed pawn', 'passed pawn far on', 'FOUND t_king_ring_weak>0', 'no shield, queens on', 'any uneven material', 'exchange for a minor', 'doubled pawns', 'isolated pawns 2+', 'pawn tension', 'pawn breaks 3+', 'kings on opposite wings', 'king in the centre', 'hanging piece', 'discovery ready', 'shut-in piece', 'locked pawns 3+', 'pinned at all', 'busy defender, present', 'busy defender, 2 or more', 'busy defender, used in the main line')}
for n, S, o in (('loss, set aside', held, loss), ('loss, all turns', held | ~held, loss), ('loss left at 16 times the nodes, all', held | ~held, left)):
    print('==', n, 'hundredths a turn %.3f' % (100 * (w * S * o).sum() / (w * S).sum())); g = np.random.default_rng(4)
    for k, f in G.items():
        p, x = excess(f, o, w * S); lo, hi = boot(lambda q: excess(f, o, q)[1], S, 400); print(f'  {k:40s} turns {100 * (w * S * f).sum() / (w * S).sum():5.1f}% share {100 * p:5.1f} excess {100 * x:+6.1f} [{100 * lo:+.1f}, {100 * hi:+.1f}]')
print('== which move was misjudged at 250,000 nodes')
J = {i: {x: es(q) for x, q in S2[i]['j'].items()} for i in C if C[i][1][0] in 'abc'}; W = {i: w[idx[i]] * float(C[i][3]) for i in J}; T = sum(W.values())
over = {i: v[idx[i]] - J[i][S2[i]['m']] for i in J}; under = {i: J[i][S2[i]['b']] - v[idx[i]] for i in J}; c1 = {i: {x: float(sg(q[0] / K)) for x, q in S2[i]['c'].items()} for i in J}
print('our move overrated more %.0f%%; better move underrated more %.0f%%' % tuple(100 * sum(W[i] for i in J if (over[i] > under[i]) == b) / T for b in (True, False)))
print('a forced look of 1,000,000 nodes at each of the two ranks them rightly: %.0f%% of the loss' % (100 * sum(W[i] for i in J if c1[i][S2[i]['b']] > c1[i][S2[i]['m']]) / T))
print('== busy pieces used within six plies after our move or after the better one'); g = np.random.default_rng(9)
def ub(i):
    o = 0
    for x in (S2[i]['m'], S2[i]['b']):
        b = chess.Board(POS[i][9]); b.push_uci(x); o |= feats.used(b, S2[i]['line'][x]) != 0
    return o
def ln(i): return ub(i), any(feats.busy(chess.Board(POS[i][9]), z) for z in (True, False))
mi = [i for i in C if C[i][1][0] in 'abc' and i in idx]; sm = [i for i in S2 if not S2[i]['big'] and i in idx]
for n, L, q in (('mistakes, by loss', mi, [W[i] for i in mi]), ('mistakes, by turns', mi, [w[idx[i]] for i in mi]), ('small differences, by turns', sm, [w[idx[i]] for i in sm])):
    a = np.array([ln(i) for i in L], float); q = np.maximum(np.array(q), 0); b = [np.average(a[z], axis=0, weights=q[z]) for z in (g.integers(0, len(L), len(L)) for _ in range(1000))]; print(f'  {n:30s} n {len(L)} used {100 * np.average(a[:, 0], weights=q):.1f} +-{196 * np.std([z[0] for z in b]):.1f}  present {100 * np.average(a[:, 1], weights=q):.1f} +-{196 * np.std([z[1] for z in b]):.1f}')
