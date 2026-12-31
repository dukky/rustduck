"""mkpos.py: games -> tune.txt (300 book lines), held.txt (700), live.txt (1,000): line;ply;startfen;moves up to the last of the four turns."""
import chess.pgn, glob, random
N = '/home/ubuntu/'
def games(fs):
    G = {}
    for f in fs:
        h = open(f)
        while (g := chess.pgn.read_game(h)) is not None:
            m = [x.uci() for x in g.mainline_moves()]
            if len(m) >= 30 and g.headers['FEN'] not in G: G[g.headers['FEN']] = m
    return G
A = games([N + 'netmean/games/M50.pgn']); B = {k: v for k, v in games(sorted(glob.glob(N + 'netgain/games/allnew-*.pgn') + glob.glob(N + 'netgain/games/*.pgn'))).items() if k not in A}
r = random.Random(1231); print(len(A), len(B))
def write(f, L):
    with open(f, 'w') as h:
        for i, (fen, m) in enumerate(L):
            p = r.randrange(2, len(m) - 8); h.write(f'{i};{p};{fen};{" ".join(m[:p + 6])}\n')
L = sorted(A.items()); r.shuffle(L); write('tune.txt', L[:300]); write('held.txt', L[300:1000]); L = sorted(B.items()); r.shuffle(L); write('live.txt', L[:1000])
