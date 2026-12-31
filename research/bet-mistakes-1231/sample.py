"""sample.py: PGNs in pgn/ -> pos.tsv: id, part (0 explore, 1 set aside), opening, weight (1/probability), game, ply, clock spent, game score, game move, fen, last moves' FEN base not needed (repetitions ignored)."""
import chess.pgn, gzip, glob, io, re, math, hashlib, random, sys
from multiprocessing import Pool
sg = lambda x: 1 / (1 + math.exp(-max(-40, min(40, x / 88))))
C = re.compile(r'([+-]?[0-9.]+|[+-]?M[0-9]+)/([0-9]+) ([0-9.]+)s')
def sc(t):
    m = C.search(t)
    if not m: return None
    s = m[1]
    return ((3000 if s[0] != '-' else -3000) if 'M' in s else 100 * float(s)), float(m[3])
def one(a):
    f, txt = a; g = chess.pgn.read_game(io.StringIO(txt)); us = g.headers['White'] == 'rustduck'; b = g.board(); T = []; op = []
    for n in g.mainline():
        cm = ' '.join(n.comments); c = sc(cm)
        if 'book' in cm: op.append(n.move.uci())
        T.append((n.ply(), b.turn == us, c, b.fen(), n.move.uci(), len(b.piece_map()), b.legal_moves.count() if b.turn == us and c else 0)); b.push(n.move)
    o = hashlib.md5(' '.join(op).encode()).hexdigest()[:10]; out = []
    for i, (p, mine, c, fen, mv, np_, lm) in enumerate(T):
        if not mine or not c or np_ < 8 or lm < 2: continue
        e = sg(c[0])
        if not .05 < e < .95: continue
        later = [sg(x[2][0]) for x in T[i + 2:i + 7:2] if x[2]]; opp = [1 - sg(x[2][0]) for x in T[i + 1:i + 8:2] if x[2]]
        d = max([0] + [e - x for x in later] + ([opp[0] - min(opp)] + [((1 - sg(T[i - 1][2][0])) - min(opp))] if opp and i and T[i - 1][2] else []))
        w = 1 + 12 * min(1, d / .15); out.append((w, o, f, p, c[1], c[0], mv, fen))
    return out
def games():
    for f in sorted(glob.glob('pgn/*.gz')):
        buf = []
        for l in gzip.open(f, 'rt'):
            if l.startswith('[Event ') and buf: yield f[4:-7], ''.join(buf); buf = []
            buf.append(l)
        yield f[4:-7], ''.join(buf)
if __name__ == '__main__':
    with Pool(int(sys.argv[2])) as P: R = [x for g in P.imap(one, games(), 40) for x in g]
    N = int(sys.argv[1]); tot = sum(r[0] for r in R); random.seed(1231); k = N / tot; seen = set(); n = 0; S = []
    for w, o, *r in R:
        p = min(1, k * w)
        if random.random() < p: S.append((p, o, r))
    random.shuffle(S)
    with open('pos.tsv', 'w') as h:
        for p, o, r in S:
            key = ' '.join(r[-1].split()[:4])
            if key in seen: continue
            seen.add(key); h.write('\t'.join(map(str, (n, int(int(o, 16) % 10 >= 6), o, f'{1 / p:.3f}', *r))) + '\n'); n += 1
    print(len(R), 'turns', n, 'sampled')
