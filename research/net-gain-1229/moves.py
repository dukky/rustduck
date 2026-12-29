"""moves.py POSITIONS ARMSDIR JUDGED: loss a move of every arm (hundredths of a point of expected score, against the best move any arm chose),
less that of the all-old arm, by the outside judges and by our own two; 95% by opening. Then new against old by kind of position."""
import sys, glob, os, collections, numpy as np, chess
P = {l.split(';')[0]: l.rstrip('\n').split(';') for l in open(sys.argv[1])}; ids = sorted(P, key=int); n = len(ids)
A = {os.path.basename(f)[:-4]: {l.split()[0]: l.split()[1] for l in open(f)} for f in glob.glob(sys.argv[2] + '/*.txt') if os.path.exists(f[:-4] + '.done')}
J = collections.defaultdict(dict)
for f in glob.glob(sys.argv[3] + '?.txt'):
    for l in open(f):
        w = l.split()
        if len(w) == 6: J[w[0]][w[1]] = np.array([float(x) for x in w[2:]])
# Scale of each judge: logistic with a draw-aware centre, fitted to the results of the games the positions come from (mean over the chosen moves)
white = {i: P[i][6].split()[1] == 'w' for i in ids}
X = np.array([np.mean(list(J[i].values()), 0) for i in ids if i in J]); Y = np.array([float(P[i][3]) if white[i] else 1 - float(P[i][3]) for i in ids if i in J])
g = np.nan_to_num(np.clip(X, -3000, 3000)); K = []
for j in range(4):
    ks = np.geomspace(5e-4, 3e-2, 200); K.append(ks[np.argmin([np.mean((1 / (1 + np.exp(-g[:, j] * k)) - Y) ** 2) for k in ks])])
print('scales, cp for a factor e:', [round(1 / k) for k in K])
es = lambda v: 1 / (1 + np.exp(-np.clip(np.nan_to_num(v), -5000, 5000) * np.array(K)))
E = {i: {m: es(v) for m, v in J[i].items()} for i in J}
def loss(arm):
    L = np.zeros((n, 4)); miss = 0
    for q, i in enumerate(ids):
        ms = {A[a][i] for a in A}
        if len(ms) < 2: continue
        if any(m not in E.get(i, {}) for m in ms): miss += 1; continue
        L[q] = np.max([E[i][m] for m in ms], 0) - E[i][A[arm][i]]
    return 100 * L, miss
op = np.array([hash(P[i][4]) for i in ids]); u, inv = np.unique(op, return_inverse=True)
def ci(d):
    m = d.mean(); s = np.bincount(inv, d - m, len(u)); return m, 1.96 * np.sqrt((s ** 2).sum()) / len(d)
base, miss = loss('old'); print(n, 'positions', len(u), 'openings; without a judged move', miss)
print(f'{"arm":10s} differs%  outside: loss - old      better/worse/equal %      ours: old judge, new judge; loss of old', *['%.3f' % x for x in base.mean(0)])
for a in sorted(A):
    L, _ = loss(a); d = L - base; o = d[:, :2].mean(1); m, c = ci(o); f = np.mean([A[a][i] != A['old'][i] for i in ids]) * 100
    print(f'{a:10s} {f:5.1f}   {m:+.3f} +-{c:.3f}   {100 * np.mean(o < -1):4.1f} {100 * np.mean(o > 1):4.1f} {f - 100 * np.mean(abs(o) > 1):4.1f}   ' + '  '.join('%+.3f +-%.3f' % ci(d[:, j]) for j in (2, 3)))
# Kinds of position
if 'new' in A:
    L, _ = loss('new'); d = (L - base)[:, :2].mean(1); D = np.array([A['new'][i] != A['old'][i] for i in ids]); V = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 0}
    F = collections.defaultdict(list); dep = []
    def hanging(b, c):   # pieces of colour c attacked by a cheaper piece, or attacked and undefended
        k = 0
        for s, p in b.piece_map().items():
            if p.color != c or p.piece_type in (1, 6): continue
            at = b.attackers(not c, s)
            if at and (not b.attackers(c, s) or min(V[b.piece_type_at(x)] or 99 for x in at) < V[p.piece_type]): k += 1
        return k
    def ring(b, c): # enemy pieces (not pawns, king) attacking the king's ring
        r = b.attacks(b.king(c)); return len({x for s in r for x in b.attackers(not c, s) if b.piece_type_at(x) not in (1, 6)})
    for i in ids:
        b = chess.Board(P[i][6]); us = b.turn; ph = sum(V[p.piece_type] for p in b.piece_map().values() if p.piece_type not in (1, 6)); bal = sum(V[p.piece_type] * (1 if p.color == us else -1) for p in b.piece_map().values())
        h = hanging(b, us) + hanging(b, not us); r = max(ring(b, us), ring(b, not us)); pins = sum(b.is_pinned(c, s) for c in (True, False) for s in chess.SquareSet(b.occupied_co[c]))
        best = max(E[i], key=lambda m: E[i][m][:2].mean()) if i in E else A['old'][i]; mv = chess.Move.from_uci(best); e = np.mean([E[i][A['old'][i]][:2].mean()]) if i in E else None
        F['all'].append(1); F['phase: 40+ of pieces'].append(ph >= 40); F['phase: 20-39'].append(20 <= ph < 40); F['phase: under 20'].append(ph < 20)
        F['material level'].append(bal == 0); F['material uneven'].append(bal != 0); F['in check'].append(b.is_check())
        t = b.is_capture(mv) or mv.promotion is not None; F['best move takes or promotes'].append(t); F['best move quiet'].append(not t); F['best move gives check'].append(b.gives_check(mv))
        F['nothing attacked'].append(h == 0); F['1 piece hangs or is attacked by a cheaper one'].append(h == 1); F['2 or more'].append(h >= 2)
        F['king ring attacked by 0-1 pieces'].append(r <= 1); F['by 2'].append(r == 2); F['by 3 or more'].append(r >= 3)
        F['no pin'].append(pins == 0); F['a pin'].append(pins > 0)
        ps = [b.pieces(1, c) for c in (True, False)]; pas = sum(not any(chess.square_file(q) in range(chess.square_file(s) - 1, chess.square_file(s) + 2) and (chess.square_rank(q) > chess.square_rank(s) if c else chess.square_rank(q) < chess.square_rank(s)) for q in ps[c]) for c in (True, False) for s in ps[0 if c else 1])
        F['no passed pawn'].append(pas == 0); F['a passed pawn'].append(pas > 0)
        F['decided (over 0.85 or under 0.15)'].append(e is not None and not .15 <= e <= .85); F['open'].append(e is None or .15 <= e <= .85)
    print('\nnew against old, outside judges: share of positions, moves differ, new better / worse (by over 1), gain a move, share of the whole gain')
    for k, v in F.items():
        v = np.array(v, bool)
        if v.sum() < 30: continue
        m = d[v].mean(); s = np.bincount(inv[v], d[v] - m, len(u)); c = 1.96 * np.sqrt((s ** 2).sum()) / v.sum()
        print(f'{k:46s} {100 * v.mean():5.1f}% {100 * D[v].mean():5.1f}%  {100 * np.mean(d[v] < -1):4.1f} {100 * np.mean(d[v] > 1):4.1f}   {-m:+.3f} +-{c:.3f}  {100 * d[v].sum() / d.sum():4.0f}%')
    s = np.sort(d); print('gain from wins, losses:', round(-d[d < 0].sum() / n, 3), round(-d[d > 0].sum() / n, 3), ' by size of the difference (1-5, 5-15, over 15): ', [round(-d[(abs(d) >= a) & (abs(d) < b)].sum() / n, 3) for a, b in ((0, 1), (1, 5), (5, 15), (15, 101))])
