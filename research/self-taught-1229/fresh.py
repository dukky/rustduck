"""fresh.py prep DIR | score DIR: does the frozen picker hold its share on positions no fit has seen?
prep: fens of game positions (every 9th ply from ply 6 of DIR/*.pgn) -> fresh.fens. Between: sharecount.py with AidPick=0 AidDump=N > fresh.dump; `prep2` keeps up to 4,000 places
(fresh.places 'beta static fen', fresh.meta, fresh.truthfens); `places fresh.places 500` > fresh.out; truth.py fresh.truthfens fresh.truth 300000."""
import sys, glob, random
if sys.argv[1] == 'prep':
    import chess.pgn
    for f in sorted(glob.glob(sys.argv[2] + '/*.pgn')):
        h = open(f)
        while g := chess.pgn.read_game(h):
            b = g.board()
            for i, m in enumerate(g.mainline_moves()):
                if i % 9 == 6 and not b.is_game_over(): print(b.fen())
                b.push(m)
elif sys.argv[1] == 'prep2':
    S = {}
    for l in open('fresh.dump'):
        w = l.rstrip('\n').split(' ', 7)
        if len(w) == 8 and w[1] == 'D' and abs(int(w[4])) <= 1500: S.setdefault((w[0], w[2] == 'Q', w[7]), w)     # one visit of each position and kind in a search
    L = list(S.values()); random.Random(3).shuffle(L); L = L[:4000]; print(len(S), len(L))
    open('fresh.places', 'w').writelines(f'{w[4]} {w[6]} {w[7]}\n' for w in L); open('fresh.meta', 'w').writelines(' '.join(w[:7]) + '\n' for w in L); open('fresh.truthfens', 'w').writelines(w[7] + '\n' for w in L)
else:
    import numpy as np
    M = [l.split() for l in open('fresh.meta')]; O = np.array([[float(x) for x in l.split()[1:]] for l in open('fresh.out') if l.startswith('L ')]); T = np.full((len(M), 2), np.nan)
    for f in glob.glob('fresh.truth.?'):
        for l in open(f): i, a, b = l.split(); T[int(i)] = float(a), float(b)
    g = np.isfinite(T).all(1); sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -5000, 5000))); t = (sg(T[:, 0] / 82) + sg(T[:, 1] / 88)) / 2; q = np.array([m[2] == 'Q' for m in M]); N = np.array([m[2] == 'N' for m in M])
    dep, be, raw, s = np.array([[float(x) for x in m[3:7]] for m in M]).T; v, B = sg(s / 173), sg(be / 173); fc, qv = O[:, 1], O[:, 8]; mg = np.array([{1: 60, 2: 120, 3: 180, 4: 270, 5: 360, 6: 450, 7: 540}.get(x, 0) for x in dep]); c = 100 * np.abs(t - B)
    D = c * ((q & (s >= be) & (t < B)) | (N & (dep < 8) & (s - mg >= be) & (t < B)) | (N & (dep < 7) & (s + 75 + 50 * dep < be) & (t >= B)) | (q & (s < be) & ((qv >= be) != (t >= B)))); W = c * ((v >= B) != (t >= B)); th = float(open('threshold.txt').read()) / 1e6; p = fc >= th
    op = np.array([int(m[0]) for m in M]); op = np.unique(op, return_inverse=True)[1]; U = op.max() + 1; wt = np.random.default_rng(1).multinomial(U, np.ones(U) / U, 1000)[:, op] * g
    f = lambda d, p: (100 * d[g & p].sum() / d[g].sum(), *np.percentile(100 * (wt @ (d * p * g)) / (wt @ (d * g)), [2.5, 97.5])); D, W = np.where(g, D, 0), np.where(g, W, 0)
    print(f'{g.sum()} fresh places from {U} searches; picked at the frozen threshold {100 * p[g].mean():.1f}%'); print('of the damage left they hold %.0f%% [%.0f, %.0f]' % f(D, p), '; of the whole %.0f%% [%.0f, %.0f]' % f(W, p)); p5 = fc >= np.quantile(fc[g], .8); print('exactly the top fifth: %.0f%% [%.0f, %.0f]' % f(D, p5), '; whole %.0f%% [%.0f, %.0f]' % f(W, p5))
