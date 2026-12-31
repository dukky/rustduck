"""games.py: rating games in pgn/ -> games.0 (pilot), games.1 (measured run), games.t (set aside for tests): game, ply, fen of own turns after the book. Split by opening line."""
import chess.pgn, gzip, glob, io, hashlib
from multiprocessing import Pool
def one(a):
    f, k, txt = a; g = chess.pgn.read_game(io.StringIO(txt)); w, b_ = g.headers['White'], g.headers['Black']
    if ('rustduck' in w) == ('rustduck' in b_): return None
    us = 'rustduck' in w; b = g.board(); op = []; T = []
    for n in g.mainline():
        cm = ' '.join(n.comments)
        if 'book' in cm: op.append(n.move.uci())
        elif b.turn == us and chess.popcount(b.occupied) >= 8 and b.legal_moves.count() > 1: T.append((n.ply(), b.fen()))
        b.push(n.move)
    return int(hashlib.md5(' '.join(op).encode()).hexdigest()[:10], 16), f'{f}-{k}', T
def games():
    k = 0
    for f in sorted(glob.glob('pgn/[0-9rm]*.gz')):
        buf = []
        for l in gzip.open(f, 'rt'):
            if l.startswith('[Event ') and buf: k += 1; yield f[4:-7], k, ''.join(buf); buf = []
            buf.append(l)
        k += 1; yield f[4:-7], k, ''.join(buf)
if __name__ == '__main__':
    H = {k: open('games.' + k, 'w') for k in '01t'}; N = dict.fromkeys('01t', 0); seen = set()
    with Pool(2) as P:
        for r in P.imap(one, games(), 20):
            if not r: continue
            o, g, T = r; k = 't' if o % 10 >= 6 else '0' if o % 10 < 2 else '1'
            for p, fen in T:
                key = ' '.join(fen.split()[:4])
                if key in seen: continue
                seen.add(key); H[k].write(f'{g}\t{p}\t{fen}\n'); N[k] += 1
    print(N)
