"""quiet.py N OUT PGN: random quiet game positions (not in check, the move played neither takes, promotes nor checks), as stored training positions are: the usual measure's kind."""
import sys, random, chess, chess.pgn
rng = random.Random(7); h = open(sys.argv[3]); F = []
while (g := chess.pgn.read_game(h)) is not None:
    b = g.board()
    for i, m in enumerate(g.mainline_moves()):
        if not b.is_check() and not b.is_capture(m) and not m.promotion and not b.gives_check(m): F.append(b.fen())
        b.push(m)
F = sorted(set(F)); rng.shuffle(F); open(sys.argv[2], 'w').writelines(f + '\n' for f in F[:int(sys.argv[1])])
