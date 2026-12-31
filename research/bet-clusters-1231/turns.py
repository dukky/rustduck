"""turns.py N: own turns of the rating games in training openings (hash % 10 < 6, the part the earlier study explored) with the board before: turns.tsv, shuffled, one line = opening, game, ply, board before, board. Up to N."""
import chess.pgn, gzip, glob, io, hashlib, random, sys
def games():
    k = 0
    for f in sorted(glob.glob('pgn/[0-9rmp]*.gz')):
        buf = []
        for l in gzip.open(f, 'rt'):
            if l.startswith('[Event ') and buf: k += 1; yield f[4:-7], k, ''.join(buf); buf = []
            buf.append(l)
        k += 1; yield f[4:-7], k, ''.join(buf)
rnd = random.Random(33); S = []; seen = set()
for f, k, txt in games():
    g = chess.pgn.read_game(io.StringIO(txt)); w, b_ = g.headers['White'], g.headers['Black']
    if (w == 'rustduck') == (b_ == 'rustduck'): continue
    us = w == 'rustduck'; op = []; T = []; b = g.board(); prev = ''
    for n in g.mainline():
        if 'book' in ' '.join(n.comments): op.append(n.move.uci())
        elif b.turn == us and chess.popcount(b.occupied) >= 8 and b.legal_moves.count() > 1 and prev: T.append((n.ply(), prev, b.fen()))
        prev = b.fen(); b.push(n.move)
    o = hashlib.md5(' '.join(op).encode()).hexdigest()[:10]
    if int(o, 16) % 10 >= 6: continue
    for t in rnd.sample(T, min(len(T), 14)):
        key = ' '.join(t[2].split()[:4])
        if key not in seen: seen.add(key); S.append((o, f'{f}-{k}', *t))
rnd.shuffle(S)
with open('turns.tsv', 'w') as h:
    for s in S[:int(sys.argv[1])]: h.write('\t'.join(map(str, s)) + '\n')
print(len(S))
