"""stream.py ARM OUT SEED MNODES [CHECK_SHARE] [START]: one worker producing candidate positions (a JSON line each) until MNODES million charged nodes.
ARM: R self-play, P self-play with every position labelled by LAB nodes (question 3), G rating games, C challenger by forecast, C0 at random, O by the free answer. START for C, C0, O: r random openings, g game positions.
Every candidate is checked with chance CHECK_SHARE, or when its forecast is over the arm's threshold (forecast.npz), so that thresholds can be compared afterwards; 'n' holds the check's nodes, 's' the nodes of play and steering."""
import sys, json, random, gzip, chess, time, os
from common import *
arm, out, seed, mn = sys.argv[1], sys.argv[2], int(sys.argv[3]), float(sys.argv[4]) * 1e6; share = float(sys.argv[5]) if len(sys.argv) > 5 else 1; start = sys.argv[6] if len(sys.argv) > 6 else 'r'
rnd = random.Random(seed); f = E(); h = open(out, 'a', buffering=1); spent = 0.0; S = 5000; TURNS = 40 if start == 'r' else 4; WIDE, MARG = int(os.environ.get('WIDE', 5)), float(os.environ.get('MARG', .04)); CAND = max(MARG, float(os.environ.get('CAND', 0)))
FC = None
if os.path.exists('forecast.py'):
    import forecast; FC = forecast.load(); LOW = float(os.environ.get('LOW', FC.low))
if arm == 'G' or start == 'g': GP = [l.rstrip('\n').split('\t') for l in open('games.' + os.environ.get('GPART', '0'))]; rnd.shuffle(GP)
def look(b):
    c, m, it = f.go(b.fen(), S); return c, m, signs(b, c, m, it) if ok(b, c) else None
def emit(g, ply, turn, b, c, m, sig, s, r=None, extra=None):
    """write a candidate, checking it if due; returns its record"""
    global spent
    p = FC(sig) if FC else 0; x = {'g': g, 'ply': ply, 't': turn, 'fen': b.fen(), 'c': c, 'm': m, 'sig': [round(z, 4) for z in sig], 'p': round(p, 5), 's': s}
    u = rnd.random() < share; x['u'] = int(u)
    if r is None and (u or FC and p >= LOW): r = check(f, b.fen(), m)
    if r: x.update(r)
    if extra: x.update(extra)
    spent += s + (r['n'] if r else 0); h.write(json.dumps(x) + '\n'); return x
def opening():
    while 1:
        b = chess.Board()
        for _ in range(rnd.choice((8, 9))):
            L = list(b.legal_moves)
            if not L: break
            b.push(rnd.choice(L))
        if b.is_game_over(): continue
        if abs(f.go(b.fen(), 1000)[0]) <= 400: return b
LAB = int(os.environ.get('LAB', 100000)); g = 0
while spent < mn:
    g += 1; gid = f'{arm}{seed}.{g}'
    if arm == 'G':
        r = GP[g % len(GP)]; b = chess.Board(r[2]); c, m, sig = look(b)
        if sig: emit(r[0], int(r[1]), 0, b, c, m, sig, S)
        else: spent += S; h.write(json.dumps({'waste': S, 'g': r[0]}) + '\n')
        continue
    if arm in 'RP':
        b = opening(); w = 0; ply = 0; dr = 0; h.write(json.dumps({'waste': 1000, 'g': gid}) + '\n')
        while ply < 160 and not b.is_game_over(claim_draw=True):
            c, m, sig = look(b)
            if sig and arm == 'P': v, bb, _ = f.go(b.fen(), LAB); spent += S + LAB; w = 0; h.write(json.dumps({'g': gid, 'ply': ply, 'fen': b.fen(), 'c': c, 'm': m, 'v': v, 'b': bb, 's': S, 'n': LAB, 'P': 1}) + '\n')
            elif sig: emit(gid, ply, ply, b, c, m, sig, S); w = 0
            else: w += 1; spent += S; h.write(json.dumps({'waste': S, 'g': gid}) + '\n')
            dr = dr + 1 if abs(c) <= 10 and ply > 80 else 0
            if w >= 2 or dr >= 10: break
            b.push_uci(m); ply += 1
        continue
    # challenger, control and ceiling: b always has the challenger to move
    if start == 'r': b = opening()
    else: r = GP[g % len(GP)]; b = chess.Board(r[2]); gid = r[0] + '.' + str(seed) + '.' + str(g)
    h.write(json.dumps({'waste': 1000, 'g': gid}) + '\n')
    for t in range(TURNS):
        if b.is_game_over(claim_draw=True): break
        fen = b.fen(); Q = []; s = 0
        for mv in b.legal_moves:
            c = f.go(fen, 100, mv.uci(), False)[0]; s += 100; Q.append((es(c), mv.uci()))
        Q.sort(reverse=True); T = [q for q in Q if q[0] >= Q[0][0] - MARG - .02][:WIDE]; D = []
        for _, u in T:
            x = b.copy(stack=8); x.push_uci(u)
            if x.is_game_over(): continue
            c, m, sig = look(x); D.append((1 - es(c), u, x, c, m, sig))
        s += S * len(D)
        if not D: break
        top = max(d[0] for d in D); D = [d for d in D if d[0] >= top - CAND and d[5]]
        if not D: spent += s; h.write(json.dumps({'waste': s, 'g': gid}) + '\n'); break
        if arm == 'O':
            R = [check(f, d[2].fen(), d[4]) for d in D]; k = max(range(len(D)), key=lambda i: (R[i]['d'], rnd.random())); d = D[k]
            emit(gid, 2 * t, t, d[2], d[3], d[4], d[5], S, R[k], {'all': [z['d'] for z in R], 'given': round(top - d[0], 4)})
        else:
            for d in D: emit(gid, 2 * t, t, d[2], d[3], d[4], d[5], s / len(D), None, {'cm': d[1], 'given': round(top - d[0], 4)})
            D = [d for d in D if d[0] >= top - MARG] or D; d = max(D, key=lambda d: FC(d[5])) if arm == 'C' else rnd.choice(D)
        b = d[2]; b.push_uci(d[4])
