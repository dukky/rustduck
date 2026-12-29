"""positions.py N OUT PGN...: N positions, spread evenly over the games, random plies after the opening (at least 6 plies apart). Line: id;game;ply;result(white);startfen;moves;fen"""
import sys, random, chess, chess.pgn
n, out, pgns = int(sys.argv[1]), sys.argv[2], sys.argv[3:]
rng = random.Random(1229); G = []
for f in pgns:
    h = open(f)
    while (g := chess.pgn.read_game(h)) is not None:
        if g.headers['Result'] == '*': continue
        G.append(g)
per = -(-n // len(G)); L = []
for gi, g in enumerate(G):
    mv = list(g.mainline_moves()); start = g.headers.get('FEN', chess.STARTING_FEN); b = g.board(); F = []
    for i, m in enumerate(mv):
        if b.legal_moves.count() > 1: F.append((i, b.fen()))
        b.push(m)
    rng.shuffle(F); T = []
    for x in F:
        if len(T) < per and all(abs(x[0] - y[0]) >= 6 for y in T): T.append(x)
    r = {'1-0': 1, '0-1': 0}.get(g.headers['Result'], .5)
    for i, fen in T: L.append(f'{g.headers.get("Round", gi)};{i};{r};{start};{" ".join(m.uci() for m in mv[:i])};{fen}')
rng.shuffle(L); L = L[:n]
open(out, 'w').writelines(f'{k};{l}\n' for k, l in enumerate(L)); print(len(G), 'games', len(L), 'positions')
