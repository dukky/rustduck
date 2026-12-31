"""path.py: the two checks of the far passed pawn."""
from load import *
from sklearn.ensemble import HistGradientBoostingRegressor as H
from sklearn.model_selection import GroupKFold
def ex(f, t, W, c):
    a = np.bincount(c, W * t * ~f, 24); n = np.bincount(c, W * ~f, 24); r = np.divide(a, n, out=np.zeros(24), where=n > 0); return ((W * f * t).sum() - (W * f * r[c]).sum()) / (W * t).sum()
t = np.load('tree.npz', allow_pickle=True); XT = t['X']; yt = (t['a'] + t['b']) / 2; ct = np.digitize(XT[:, col['npm']], [20, 36, 50]) * 6 + np.digitize(np.abs(yt - .5), [.08, .22]) * 2 + (XT[:, col['captures']] >= 3); ot = np.unique(t['o'], return_inverse=True)[1]
fr = lambda x: (x[:, col['u_passed_far']] + x[:, col['t_passed_far']]) > 0; ps = lambda x: (x[:, col['u_passed']] + x[:, col['t_passed']]) > 0; ki = lambda x: x[:, col['t_king_ring_weak']] > 0; bu = lambda x: (x[:, col['u_busy_defenders']] + x[:, col['t_busy_defenders']]) > 0
print('(1) excess share: our squared error | the judges\' disagreement'); g = np.random.default_rng(1)
for nm, x, a, b, vv, W, c, o in (('turns, all', X, sg(yp / 82), sg(yo / 88), v, w, cell, opi), ('tree', XT, t['a'], t['b'], t['v'], np.ones(len(yt)), ct, ot)):
    Q = g.multinomial(o.max() + 1, np.ones(o.max() + 1) / (o.max() + 1), 300)
    for n, f in (('passed', ps), ('passed far', fr), ('their king ring weak', ki), ('busy', bu)):
        r = [(100 * ex(f(x), q, W, c), 196 * np.std([ex(f(x), q, W * z[o], c) for z in Q])) for q in ((vv - (a + b) / 2) ** 2, (a - b) ** 2)]; print(f'  {nm:10s} {n:22s} {r[0][0]:+.1f} +-{r[0][1]:.1f} | {r[1][0]:+.1f} +-{r[1][1]:.1f}')
def path(F_):
    b = chess.Board(F_); o = []
    for c in (b.turn, not b.turn):
        best = None; W_ = c; up = 8 if W_ else -8; rk = lambda s: chess.square_rank(s) if W_ else 7 - chess.square_rank(s)
        for s in b.pieces(1, c):
            if any(abs(chess.square_file(q) - chess.square_file(s)) <= 1 and rk(q) > rk(s) for q in b.pieces(1, not c)): continue
            if best is None or rk(s) > rk(best): best = s
        if best is None: o += [np.nan] * 11; continue
        s = best; P_ = [s + up * i for i in range(1, 8 - rk(s))]; x = b.copy(stack=False); x.remove_piece_at(s); A = lambda q, z: bool(x.attackers_mask(z, q)); pr = P_[-1]
        rb = [q for q in chess.SquareSet(chess.BB_FILES[chess.square_file(s)]) if rk(q) < rk(s) and b.piece_type_at(q) in (4, 5) and not chess.between(q, s) & b.occupied]
        o += [len(P_), sum(bool(b.occupied_co[c] & chess.BB_SQUARES[q]) for q in P_), sum(bool(b.occupied_co[not c] & chess.BB_SQUARES[q]) for q in P_), sum(A(q, not c) for q in P_), sum(A(q, not c) and not A(q, c) for q in P_), A(P_[0], not c), chess.square_distance(b.king(not c), pr) - len(P_), chess.square_distance(b.king(c), pr), chess.square_distance(b.king(not c), s), any(b.color_at(q) == c for q in rb), any(b.color_at(q) != c for q in rb)]
    return o
far = [np.where(fr(X))[0], np.where(fr(XT))[0]]; F2 = [fen[j] for j in far[0]] + list(t['f'][far[1]]); Pp = np.array([path(z) for z in F2], float); B_ = np.vstack([X[far[0]], XT[far[1]]]); tr = np.r_[np.zeros(len(far[0])), np.ones(len(far[1]))]; o = np.r_[opi[far[0]], opi.max() + 1 + ot[far[1]]]
import subprocess
open('ff.txt', 'w').write('\n'.join(F2) + '\n'); s = [l.split() for l in subprocess.run(['./bin/acts'], input='acts ff.txt\nquit\n', capture_output=True, text=True).stdout.splitlines() if len(l) > 2000]; st = sg(np.array([int(q[1]) for q in s], float) / K); Y0 = np.r_[y[far[0]], yt[far[1]]]; V_ = np.r_[v[far[0]], t['v'][far[1]]]; free = np.nan_to_num(Pp[:, 3] == 0) * 1.
base = np.c_[B_, tr, st, V_]; sh = Pp[np.random.default_rng(3).permutation(len(Pp))]
def r2(Z, Y):
    p = np.zeros(len(Y))
    for sd in range(3):
        for a, b in GroupKFold(8, shuffle=True, random_state=sd).split(Z, groups=o): p[b] += H(max_iter=100, learning_rate=.04, max_leaf_nodes=6, min_samples_leaf=50, l2_regularization=10, random_state=sd).fit(Z[a], Y[a]).predict(Z[b]) / 3
    return (Y - p) ** 2
u, oi = np.unique(o, return_inverse=True); Q = g.multinomial(len(u), np.ones(len(u)) / len(u), 1000)
print(f'(2) far passed pawns: {len(Y0)} positions; error foretold out of fold, % of its square')
for nm, Y in (('static value', st - Y0), ('value after a search', V_ - Y0), ('planted, search value', V_ - Y0 + .03 * free)):
    v0 = (Y - Y.mean()) ** 2; e0, e1, e2 = r2(base, Y), r2(np.c_[base, Pp], Y), r2(np.c_[base, sh], Y); f = lambda d: (100 * d.sum() / v0.sum(), *np.percentile([100 * (q[oi] * d).sum() / (q[oi] * v0).sum() for q in Q], [2.5, 97.5])); print(f'  {nm:24s} ordinary concepts %.1f [%.1f, %.1f]' % f(v0 - e0), '| path facts add %.1f [%.1f, %.1f]' % f(e0 - e1), '| shuffled add %.1f [%.1f, %.1f]' % f(e0 - e2))
