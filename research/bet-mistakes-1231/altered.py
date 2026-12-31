"""altered.py: which pieces, moved a step, take the error away. For each piece the mean drop of |our error| over its shifts, less the mean of the position; by kind of piece, badly and well judged positions."""
import glob, collections, feats
from load import *
R = [l.rstrip('\n').split('\t') for f in glob.glob('al.?') for l in open(f)]; g = np.random.default_rng(1)
def tags(b, s):
    p = b.piece_at(s); c = p.color; W_ = c; rk = chess.square_rank(s) if W_ else 7 - chess.square_rank(s); o = [chess.piece_name(p.piece_type)]
    if p.piece_type == 1:
        op_ = [q for q in chess.scan_forward(b.pawns & b.occupied_co[not c]) if abs(chess.square_file(q) - chess.square_file(s)) <= 1 and (chess.square_rank(q) if W_ else 7 - chess.square_rank(q)) > rk]
        o.append(('passed pawn, far' if rk >= 4 else 'passed pawn, not far') if not op_ else 'other pawn'); o += ['pawn beside its king'] if chess.square_distance(s, b.king(c)) <= 2 else []; o += ['pawn beside the enemy king'] if chess.square_distance(s, b.king(not c)) <= 2 else []
    elif p.piece_type != 6:
        if s in {q[0] for q in feats.pins(b, c)}: o.append('pinned piece')
        if s in feats.busy(b, c): o.append('busy defender')
        if chess.square_distance(s, b.king(not c)) <= 3: o.append('piece near the enemy king')
        if chess.square_distance(s, b.king(c)) <= 2: o.append('piece near its own king')
        if b.attackers_mask(not c, s) and not b.attackers_mask(c, s): o.append('hanging piece')
        if b.attacks_mask(s) & chess.BB_KING_ATTACKS[b.king(not c)]: o.append('piece hitting the enemy king\'s squares')
    if any(b.is_attacked_by(c, s) and False for _ in ()): pass
    return o
for kind in ('bad', 'good'):
    D = collections.defaultdict(lambda: collections.defaultdict(list)); n = 0; base = []; gone = []
    for i, k, o in R:
        if k != kind: continue
        o = json.loads(o); b = chess.Board(POS[int(i)][9]); e0 = o[0][1] - o[0][2]; pc = collections.defaultdict(list)
        if kind == 'bad' and abs(e0) < .05: continue
        n += 1
        for m_, a, z in o[1:]:
            if .03 < z < .97: pc[m_[:2]].append(abs(e0) - abs(a - z))
        if len(pc) < 5: continue
        M_ = {s: np.mean(x) for s, x in pc.items()}; mu = np.mean(list(M_.values())); base.append(mu / max(abs(e0), 1e-9) if kind == 'bad' else mu); best = max(M_, key=M_.get); gone.append(M_[best] / abs(e0) if kind == 'bad' else 0)
        for s, x in M_.items():
            for t in tags(b, chess.parse_square(s)): D[t][i].append(x - mu); D[t + ' (is the best)'][i].append(float(s == best) - 1 / len(M_))
    print(f'== {kind}: {n} positions; any shift changes the error by {np.mean(base):+.3f}; the best piece removes {np.median(gone):.2f} of it (median)')
    for t in sorted(D):
        x = np.array([np.sum(z) for z in D[t].values()]); m_ = np.array([len(z) for z in D[t].values()]); q = g.integers(0, len(x), (500, len(x))); d = x[q].sum(1) / m_[q].sum(1)
        print(f'  {t:52s} n {len(x):4d}  {100 * x.sum() / m_.sum():+.2f} +-{196 * d.std():.2f}')
