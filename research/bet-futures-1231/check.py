"""check.py NAME: the events and present facts of a deep file worked out again with python-chess, piece by piece."""
import sys, chess, numpy as np
from rec import load
r, x = load(sys.argv[1]); fen = [l.rstrip('\n').split('\t') for l in open(sys.argv[1] + '.fen')]
assert len(fen) == len(r)
def guards(b, s): return {t for t in b.attackers(b.color_at(s), s)}
def aimed(b, s):
    p = b.piece_at(s); k = b.king(not p.color)
    if p.piece_type not in (3, 4, 5): return False
    df, dr = chess.square_file(s) - chess.square_file(k), chess.square_rank(s) - chess.square_rank(k)
    diag, orth = abs(df) == abs(dr), df == 0 or dr == 0
    if not (diag and p.piece_type in (3, 5) or orth and p.piece_type in (4, 5)): return False
    return len(chess.SquareSet(chess.between(s, k)) & chess.SquareSet(b.occupied)) <= 1
def passed(b, s):
    p = b.piece_at(s)
    if p.piece_type != 1: return False
    f, k = chess.square_file(s), chess.square_rank(s)
    return not any(abs(chess.square_file(e) - f) <= 1 and (chess.square_rank(e) > k if p.color else chess.square_rank(e) < k) for e in b.pieces(1, not p.color))
def unpack(m):
    kind = {5: None, 1: chess.KNIGHT, 2: chess.BISHOP, 3: chess.ROOK, 4: chess.QUEEN}
    return m & 63, m >> 6 & 63
bad = n = 0
for i in range(len(r)):
    b = chess.Board(fen[i][2]); flip = 0 if b.turn else 56; w0 = {s: s for s in chess.SquareSet(b.occupied)}
    root = chess.Board(fen[i][0]); root.push_uci(fen[i][1]); assert root.board_fen() == b.board_fen()
    for s in range(64):
        p = b.piece_at(s ^ flip); assert r['board'][i][s] == (0 if p is None else p.piece_type + (0 if p.color == b.turn else 6))
    def facts(b, w):
        g = {w[s]: {w[t] for t in guards(b, s)} for s in w}
        return g, {w[s] for s in w if aimed(b, s)}, {w[s] for s in w if passed(b, s)}
    f0 = facts(b, w0); w = dict(w0); got = r['ev'][i]
    now = r['now'][i]
    for s in w0:
        att = b.attackers(not b.color_at(s), s); df = f0[0][s]; kinds = [b.piece_type_at(a) for a in att]
        e = [len(att) > 0, len(df) > 0, len(att) > 1, len(df) > 1, any(k < b.piece_type_at(s) for k in kinds), len(att) > 0 and not df, s in f0[1], s in f0[2]]
        v = int(now[s ^ flip]); n += 8; bad += sum(bool(v >> j & 1) != e[j] for j in range(8))
    for p in range(int(r['plies'][i])):
        m = int(r['line'][i][p]); a, z = unpack(m); mv = [q for q in b.legal_moves if q.from_square == a and q.to_square == z]
        assert mv, (fen[i], p, m); mv = mv[0]
        if len([q for q in b.legal_moves if q.from_square == a and q.to_square == z]) > 1: mv = chess.Move(a, z, 5)
        if b.is_en_passant(mv): w.pop(chess.square(chess.square_file(z), chess.square_rank(a)))
        if b.is_castling(mv):
            k = z > a; w[z - 1 if k else z + 1] = w.pop(z + 1 if k else z - 2)
        w[z] = w.pop(a); b.push(mv)
        if p in (1, 3):
            f = facts(b, w); alive = set(w.values())
            for s in w0:
                v = int(got[s ^ flip]) >> (0 if p == 1 else 5) & 31
                e = 1 if s not in alive else (2 * bool(f0[0][s] - f[0][s]) + 4 * bool(f[0][s] - f0[0][s]) + 8 * (s in f[1] and s not in f0[1]) + 16 * (s in f[2] and s not in f0[2]))
                n += 5; bad += v != e
                if v != e and bad < 9: print(i, p, chess.square_name(s), v, e, fen[i], line)
print(len(r), 'children', n, 'facts', bad, 'wrong')
