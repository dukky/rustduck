"""groups.py [explore|held]: every written group: plain and excess share of the value's error and of the loss, 95% by opening; shuffled controls. Data-made groups come from found.json."""
import sys, os
from load import *
import feats
part = sys.argv[1] if len(sys.argv) > 1 else 'explore'; S = held if part == 'held' else ~held
c = lambda k: X[:, col[k]]; ei = lambda k, n=1: (c('u_' + k) >= n) | (c('t_' + k) >= n); W = w * S
us = np.array([feats.used(chess.Board(fen[j]), (S1[i]['p'][2])) or feats.used(chess.Board(fen[j]), (S1[i]['o'][2])) for j, i in enumerate(ids)])
G = {'busy defender, present': ei('busy_defenders'), 'busy defender, 2 or more': c('u_busy_defenders') + c('t_busy_defenders') >= 2, 'busy defender, used in the main line': us != 0, 'pinned to king': ei('pinned_to_king'), 'pinned to a piece': ei('pinned_to_piece'), 'pinned at all': ei('pinned_to_king') | ei('pinned_to_piece'),
 'hanging piece': ei('hanging'), 'attacked by a cheaper piece': ei('attacked_by_cheaper'), 'shut-in piece': ei('shut_in'), 'two shut-in pieces, one side': ei('shut_in', 2), 'low mobility gap': abs(c('u_safe_mobility') - c('t_safe_mobility')) >= 12, 'discovery ready': ei('discovery'), 'fork square': ei('fork_square'),
 'passed pawn': ei('passed'), 'passed pawn far on': ei('passed_far'), 'connected passed pawns': ei('passed_connected', 2), 'protected passed pawn': ei('passed_protected'), 'blocked passed pawn': ei('passed_blocked'), 'passed pawns on both sides': (c('u_passed') > 0) & (c('t_passed') > 0),
 'king ring weak (3+ squares)': ei('king_ring_weak', 3), 'three or more attackers at king': ei('king_attackers', 3), 'king outnumbered by 6+': ei('outnumbered_at_king', 6), 'pawn storm (2+)': ei('storm', 2), 'king walked out': ei('king_walked') & (c('queens') > 0), 'king in the centre': ei('king_centre'), 'kings on opposite wings': c('kings_opposite_wings') > 0, 'no shield, queens on': (np.minimum(c('u_shield'), c('t_shield')) == 0) & (c('queens') > 0),
 'locked pawns 3+': c('locked_pawns') >= 3, 'locked pawns 4+': c('locked_pawns') >= 4, 'pawn breaks 3+': c('u_breaks') + c('t_breaks') >= 3, 'pawn tension': c('u_levers') + c('t_levers') >= 2, 'backward pawn': ei('backward'), 'isolated pawns 2+': ei('isolated', 2), 'doubled pawns': ei('doubled'),
 'opposite bishops': c('opposite_bishops') > 0, 'pure opposite bishops': c('pure_opposite_bishops') > 0, 'bad bishop': ei('bad_bishop'), 'bishop pair on one side': c('bishop_pair_edge') > 0, 'knight against bishop': c('knight_vs_bishop') > 0, 'outpost knight': ei('outpost_knight'), 'rim knight': ei('rim_knight'), 'pieces at home (3+)': ei('minor_home', 3), 'rook not out': ei('rook_undeveloped', 2) , 'space gap 2+': abs(c('u_space') - c('t_space')) >= 2, 'rook on 7th': ei('rook_7th'),
 'exchange for a minor': c('exchange') > 0, 'queen for pieces': c('queen_for_pieces') > 0, 'rook for two minors': c('rook_for_two') > 0, 'piece for pawns': c('piece_for_pawns') > 0, 'any uneven material': (c('exchange') + c('queen_for_pieces') + c('rook_for_two') + c('piece_for_pawns')) > 0, 'pawn down or up, else even': (abs(c('pawn_diff')) >= 1) & (abs(c('mat_diff')) == abs(c('pawn_diff'))), 'two or more points of material': abs(c('mat_diff')) >= 2,
 'queenless middlegame': c('queenless_middlegame') > 0, 'rook ending': c('rook_ending') > 0, 'all pawns on one wing': c('pawns_one_wing') > 0, 'no progress for 20 plies': c('quiet_moves_50') >= 20, 'in check': c('in_check') > 0, 'pieces far from king (4+)': ei('far_from_king', 4)}
if os.path.exists('found.json'):
    for r in json.load(open('found.json')): G['FOUND ' + r['name']] = np.all([(X[:, col[a]] > t) if s else (X[:, col[a]] <= t) for a, s, t in r['rule']], 0)
if os.path.exists('clusters.npy'):
    cc = np.load('clusters.npy')
    for k in range(cc.max() + 1): G[f'CLUSTER {k}'] = cc == k
sq = e ** 2; g = np.random.default_rng(7)
if __name__ == '__main__':
    print(part, S.sum(), 'turns,', len(np.unique(opi[S])), 'openings; scale', K, '; mean squared error x1e4 %.1f, mean loss %.3f hundredths' % (1e4 * (W * sq).sum() / W.sum(), 100 * (W * loss).sum() / W.sum())); O = []; sh = []
    for n, f in G.items():
        fr = (W * f).sum() / W.sum()
        if (f & S).sum() < 25: continue
        p, x = excess(f, sq, W); lo, hi = boot(lambda q: excess(f, sq, q)[1], S); se = (hi - lo) / 3.92; pl, xl = excess(f, loss, W); l2, h2 = boot(lambda q: excess(f, loss, q)[1], S)
        O.append((x / se, f'{n:44s} {100 * fr:5.1f}% | value: share {100 * p:5.1f} excess {100 * x:+6.1f} [{100 * lo:+.1f}, {100 * hi:+.1f}] z {x / se:+5.1f} | loss: share {100 * pl:5.1f} excess {100 * xl:+6.1f} [{100 * l2:+.1f}, {100 * h2:+.1f}]'))
        z = f.copy()
        for k in range(24): j = np.where((cell == k) & S)[0]; z[j] = f[g.permutation(j)]
        q = excess(z, sq, W)[1]; sh.append((abs(q), abs(q) > 1.96 * se))
    print('\n'.join(t for _, t in sorted(O, reverse=True))); print('shuffled labels: %d of %d outside 1.96 se; largest excess %.1f%%' % (sum(b for _, b in sh), len(sh), 100 * max(a for a, _ in sh)))
