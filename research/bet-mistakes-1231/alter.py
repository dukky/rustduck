"""alter.py PART PARTS N: N misjudged turns (largest value errors, exploratory part) and N matched well-judged ones; each piece a step aside (up to 3 squares, no captures, legal, no new check), our engine and one judge 30,000 nodes each: al.PART."""
import sys, os
from load import *
from eng import E
a, n, N = map(int, sys.argv[1:4]); out = f'al.{a}'; done = {int(l.split('\t')[0]) for l in open(out)} if os.path.exists(out) else set(); g = np.random.default_rng(5)
ok = ~held & (np.abs(sg(yp / 82) - sg(yo / 88)) < .08) & (np.abs(y - .5) < .35) & (X[:, col['in_check']] == 0); bad = [j for j in np.argsort(-np.abs(e)) if ok[j]][:N]; used = set(bad); good = []
for j in bad:
    z = [k for k in np.where((cell == cell[j]) & ok & (np.abs(e) < .02))[0] if k not in used]
    if z: k = int(g.choice(z)); used.add(k); good.append(k)
m_, p_ = E('m'), E('p', 16)
with open(out, 'a', buffering=1) as f:
    for q, (kind, j) in enumerate([('bad', j) for j in bad] + [('good', j) for j in good]):
        if q % n != a or ids[j] in done: continue
        b = chess.Board(fen[j]); o = []; r = lambda F: (float(sg(m_.val(F, 30000)[0] / K)), float(sg(p_.val(F, 30000)[0] / 82))); o.append(['base', *r(fen[j])])
        for s, pc in b.piece_map().items():
            t = [q2 for q2 in (chess.SquareSet(chess.BB_KING_ATTACKS[s]) if pc.piece_type != 1 else chess.SquareSet(chess.BB_FILES[chess.square_file(s)] & chess.BB_KING_ATTACKS[s])) if not b.piece_at(q2) and not (pc.piece_type == 1 and chess.square_rank(q2) in (0, 7))]; g.shuffle(t)
            for q2 in t[:3]:
                x = b.copy(stack=False); x.remove_piece_at(s); x.set_piece_at(q2, pc); x.castling_rights = x.clean_castling_rights(); x.ep_square = None
                if x.is_valid() and not x.is_check(): o.append([chess.square_name(s) + chess.square_name(q2), *r(x.fen())])
        f.write(f'{ids[j]}\t{kind}\t{json.dumps(o)}\n')
