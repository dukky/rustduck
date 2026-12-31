"""common.py: UCI engines by pipe, the 5,000-node look with its signs, the check, the judges."""
import subprocess, math, os, chess
B = {'f': './rustduck', 'p': '../inputdisc/bin/plenty', 'o': '../inputdisc/bin/obsidian'}
K = 142
sg = lambda x: 1 / (1 + math.exp(-max(-40, min(40, x))))
es = lambda c: sg(c / K)
class E:
    def __init__(s, k='f', h=8):
        s.p = subprocess.Popen([B[k]], stdin=-1, stdout=-1, text=True); s.w(f'uci\nsetoption name Hash value {h}\nsetoption name Threads value 1\n'); s.n = 0
    def w(s, t): s.p.stdin.write(t); s.p.stdin.flush()
    def go(s, fen, n, mv='', clear=True):
        """cleared search -> (cp for the side to move in fen, best move, iterations [(depth, seldepth, nodes, cp, move)])"""
        s.w(('ucinewgame\n' if clear else '') + f'position fen {fen}' + (f' moves {mv}' if mv else '') + f'\ngo nodes {n}\n'); it = []; last = 0
        while not (l := s.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('engine died')
            t = l.split()
            if 'nodes' in t: last = int(t[t.index('nodes') + 1])
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i = t.index('score'); v = int(t[i + 2]); c = max(-3000, min(3000, v)) if t[i + 1] == 'cp' else (3000 if v > 0 else -3000)
                g = lambda k: int(t[t.index(k) + 1]) if k in t else 0
                it.append((g('depth'), g('seldepth'), g('nodes'), c, t[t.index('pv') + 1] if 'pv' in t and len(t) > t.index('pv') + 1 else ''))
        s.n += n; g = -1 if mv else 1; c = it[-1][3] if it else 0
        return c * g, l.split()[1], it
SIG = 'es close swing range changes lastchange lastshare depth sel npm pieces capt checks incheck legal mcap d1gap'.split()
V = {2: 3, 3: 3, 4: 5, 5: 9}
def signs(b, c, m, it):
    """signs of a 5,000-node look, nothing else"""
    L = list(b.legal_moves); npm = sum(V[t] * chess.popcount(b.pieces_mask(t, True) | b.pieces_mask(t, False)) for t in V)
    late = [x for x in it if x[2] >= 300] or it[-1:]; k1 = [x for x in it if x[2] <= 1000] or it[:1]; e = es(c); q = [es(x[3]) for x in late]; ch = sum(x[4] != y[4] for x, y in zip(late, late[1:])); mv = chess.Move.from_uci(m)
    lc = next((x[2] for x, y in zip(it[::-1], it[-2::-1]) if x[4] != y[4]), 0)
    return [e, abs(e - .5), e - es(k1[-1][3]) if k1 else 0, max(q) - min(q) if q else 0, ch, int(bool(it) and (it[-1][4] != m or len(it) > 1 and it[-1][4] != it[-2][4])), lc / 5000, it[-1][0] if it else 0, it[-1][1] if it else 0, npm, chess.popcount(b.occupied),
            sum(b.is_capture(x) for x in L), sum(b.gives_check(x) for x in L), int(b.is_check()), len(L), int(b.is_capture(mv)), e - es(it[0][3]) if it else 0]
def ok(b, c): return .05 < es(c) < .95 and chess.popcount(b.occupied) >= 8 and b.legal_moves.count() > 1
def check(f, fen, m):
    """the check: {v50, b, d, vm, vb, n}; d = loss of m by F itself"""
    v, b, _ = f.go(fen, 50000)
    if b == m: return {'v': v, 'b': b, 'd': 0.0, 'n': 50000}
    (x, bm, _), (y, bb, _) = f.go(fen, 25000, m), f.go(fen, 25000, b)
    return {'v': v, 'b': b, 'd': round(es(y) - es(x), 4), 'vm': x, 'vb': y, 'bm': bm, 'bb': bb, 'n': 100000}
