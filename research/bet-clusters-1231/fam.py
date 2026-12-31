"""fam.py PART PARTS [N]: a JSON line a family (seed or control) with all its neighbours looked at and judged: fam.PART. Resumes."""
import sys, json, os, random, chess
from eng import *
a, n = int(sys.argv[1]), int(sys.argv[2]); N = int(sys.argv[3]) if len(sys.argv) > 3 else 10 ** 9; out = f'fam.{a}'
f, f2, p, o, v = E('f'), E('f', 40), E('p'), E('o'), E('v'); p4, o4 = E('p', 32), E('o', 32)
men = lambda F: sum(c.isalpha() for c in F.split()[0])
def named(F, eng=f):
    """roots: F at 250,000 (the mistake maker), judges, and the two cheap looks"""
    return {'f': eng.go(F, 250000), 'p': p.go(F, 100000), 'o': o.go(F, 100000), 'f5': f.go(F, 5000), 'v': v.go(F, 25000)}
def look(F, extra=(), eng=f):
    b = chess.Board(F); r = {'fen': F, 'r': named(F, eng)}; M = {x[1] for x in r['r'].values()} | {x for x in extra if chess.Move.from_uci(x) in b.legal_moves}
    J = r['j'] = {x: [p.go(F, 200000, x)[0], o.go(F, 200000, x)[0]] for x in sorted(M)} if len(M) > 1 else {}
    if J:
        for who, by in (('f', 'fpo'), ('f5', ('f', 'p', 'o', 'f5'))):
            m = r['r'][who][1]; z = {r['r'][k][1]: ej(J[r['r'][k][1]]) for k in by}; t = max(z, key=z.get); r['l_' + who] = d = round(z[t] - z[m], 4); r['t_' + who] = t
            if d >= .04:
                c = r.setdefault('c', {})
                for x in (m, t):
                    if x not in c: c[x] = [p4.go(F, 1000000, x)[0], o4.go(F, 1000000, x)[0]]
    return r
def sensible(F):
    """moves within 10 hundredths of the best by 1,000 nodes after each, best first"""
    b = chess.Board(F); q = sorted(((es(f.go(F, 1000, m.uci())[0]), m.uci()) for m in b.legal_moves), reverse=True); return [x for s, x in q if s >= q[0][0] - .10]
def push(F, u): b = chess.Board(F); b.push_uci(u); return b.fen()
live = lambda F: chess.Board(F).legal_moves.count() > 1 and men(F) >= 5
def edit(F, kind, rnd, v0):
    """one small change of the board, or None"""
    b = chess.Board(F); T = []
    if kind == 'pair':
        for t in (1, 2, 3, 4, 5): T += [((x, None), (y, None)) for x in b.pieces(t, True) for y in b.pieces(t, False)]
        k = [t for t in (1, 2, 3, 4, 5) if b.pieces(t, True) and b.pieces(t, False)]
        if not k: return None
        t = rnd.choice(k); T = [q for q in T if b.piece_type_at(q[0][0]) == t]
    elif kind == 'king': T = [((s, q),) for c in (True, False) for s in [b.king(c)] for q in chess.SquareSet(chess.BB_KING_ATTACKS[s]) if not b.piece_at(q)]
    else: T = [((s, s + d),) for c, d in ((True, 8), (False, -8)) for s in b.pieces(1, c) if not b.piece_at(s + d) and 0 < chess.square_rank(s + d) < 7]
    rnd.shuffle(T)
    for q in T[:12]:
        x = b.copy(stack=False)
        for s, d in q:
            pc = x.remove_piece_at(s)
            if d is not None: x.set_piece_at(d, pc)
        x.castling_rights = x.clean_castling_rights(); x.ep_square = None
        if x.is_valid() and (b.is_check() or not x.is_check()) and x.legal_moves.count() > 1 and abs(es(f.go(x.fen(), 1000)[0]) - v0) <= .15: return x.fen()
def around(r, k, rnd, ban=(), short=False):
    """[(kind, fen)] round the board of ply k of the game"""
    F = r['fens'][k]; R = []; seen = {F.split(' ')[0]}; v0 = es(f.go(F, 1000)[0])
    def add(kind, G):
        if G and G.split(' ')[0] not in seen and live(G): seen.add(G.split(' ')[0]); R.append((kind, G)); return True
    if k > 0:
        S = [x for x in sensible(r['fens'][k - 1])]; rnd.shuffle(S); c = 0
        for x in S:
            c += bool(c < 3 and add('sib', push(r['fens'][k - 1], x)))
    S = sensible(F); rnd.shuffle(S); c = 0; one = 0
    for x in (S * 3)[:9]:
        if c == 3: break
        G = push(F, x)
        if not chess.Board(G).legal_moves.count(): continue
        if not one: one = bool(add('one', G))
        H = sensible(G)
        c += bool(H and add('two', push(G, rnd.choice(H))))
    for kind, c in (('king', 1), ('pawn', 2), ('pair', 1)):
        for _ in range(c): add(kind, edit(F, kind, rnd, v0))
    if short: return [x for x in R if x[0] != 'one']
    for kind, c in (('far2', 2), ('far4', 4)):
        for _ in range(2):
            G = F
            for _ in range(c): G = G and (edit(G, rnd.choice(('king', 'pawn', 'pawn', 'pair')), rnd, v0) or G)
            if sum(x != y for x, y in zip(str(chess.Board(F)), str(chess.Board(G)))) >= 2: add(kind, G)
    i = r['own'].index(k)
    for d in (1, 3, 6):
        for j in (i - d, i + d):
            if 0 <= j < len(r['own']) and r['own'][j] not in ban: add(f'g{d}', r['fens'][r['own'][j]])
    return R
def family(r, k, kind, rnd, m='', b='', ban=(), short=False):
    F = r['fens'][k]; t = F.split(); t[4] = '0'; t[5] = str(int(t[5]) % 40 + 20)
    q = {'id': r['id'], 'type': kind, 'game': r['game'], 'w': r['w'], 'part': r['part'], 'op': r['op'], 'm': m, 'b': b, 'k': k, 'men': men(F)}
    q['base'] = look(F, (m, b) if m else ()); q['same'] = look(' '.join(t), eng=f2); q['nb'] = [dict(look(G, (m, b) if m and x != 'one' else ()), kind=x) for x, G in around(r, k, rnd, ban, short)]; return q
def control(r, rnd):
    c0 = abs(es(f.go(r['fen'], 5000)[0]) - .5); mid = men(r['fen']) >= 23
    C = [k for k in r['own'] if abs(k - r['k']) >= 8 and (men(r['fens'][k]) >= 23) == mid and men(r['fens'][k]) >= 8]; C = sorted((abs(abs(es(f.go(r['fens'][k], 5000)[0]) - .5) - c0), k) for k in C)
    easy = hard = None
    for d, k in C[:12]:
        if d > .2 or easy is not None and hard is not None: break
        if easy is not None and abs(k - easy) < 4: continue
        x = look(r['fens'][k])
        if x.get('l_f', 0) >= .01: continue
        if hard is None and x['j'] and not chess.Board(r['fens'][k]).is_check(): hard = k
        elif easy is None: easy = k
    return easy if easy is not None else hard, hard if easy is not None else None
if __name__ == '__main__':
    S = json.load(open('seeds.json')); done = set()
    if os.path.exists(out): done = {json.loads(l)['id'] for l in open(out) if l.endswith('\n')}
    order = list(range(len(S))); random.Random(6).shuffle(order)
    with open(out, 'a', buffering=1) as h:
        for z in [i for q, i in enumerate(order[:N]) if q % n == a]:
            r = S[z]
            if r['id'] in done: continue
            rnd = random.Random(r['id']); s = family(r, r['k'], 'seed', rnd, r['m'], r['b']); k, k2 = control(r, rnd); c = d = None
            if k is not None: c = family(r, k, 'ctl', rnd, ban=[x for x in r['own'] if abs(x - r['k']) <= 2])
            if k2 is not None: d = family(r, k2, 'hard', rnd, ban=[x for x in r['own'] if abs(x - r['k']) <= 2], short=True)
            h.write(json.dumps({'id': r['id'], 'seed': s, 'ctl': c, 'hard': d}) + '\n')
