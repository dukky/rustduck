"""show.py N: the N costliest real mistakes (weight x loss capped, exploratory part) as text for reading."""
import sys
from load import *
C = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('misjudged.tsv')}
R = [(w[idx[i]] ** .5 * float(C[i][3]), i) for i in C if not held[idx[i]] and C[i][1] != 'judges take it back' and float(C[i][3]) > .02]; R.sort(reverse=True)
def san(f, line, n=7):
    b = chess.Board(f); o = []
    for u in line.split()[:n]:
        try: m = b.parse_uci(u); o.append(b.san(m)); b.push(m)
        except ValueError: break
    return ' '.join(o)
for _, i in R[:int(sys.argv[1])]:
    r, s, c = S2[i], S1[i], C[i]; F_ = POS[i][9]; z = {x: es(q) for x, q in r['j'].items()}; b = chess.Board(F_); x = c[5]; o = {q: float(sg(t[0] / K)) for q, t in r['c'].items()}
    side = lambda col_: ('W ' if col_ else 'B ') + ' '.join(p.symbol().upper().replace('P', '') + chess.square_name(q) for q, p in sorted(b.piece_map().items(), key=lambda t: -t[1].piece_type) if p.color == col_)
    print(f"#{i} [{c[1][0]}] {F_}\n {side(True)}\n {side(False)}\n us {'White' if b.turn else 'Black'}: value ours {v[idx[i]]:.2f} judges {y[idx[i]]:.2f}; played {b.san(chess.Move.from_uci(r['m']))} {z[r['m']]:.2f} (we think {o[r['m']]:.2f}) better {b.san(chess.Move.from_uci(r['b']))} {z[r['b']]:.2f} (we think {o[r['b']]:.2f}); 16x plays {b.san(chess.Move.from_uci(r['m4'][1]))}\n after ours: {san(F_, r['m'] + ' ' + r['line'][r['m']])}\n after better: {san(F_, r['b'] + ' ' + r['line'][r['b']])}")
