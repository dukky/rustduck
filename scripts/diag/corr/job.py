"""Diagnostic for the correctness fixes: each on/off switch (CORR bitmask) on recorded match positions.
R: mover is ahead and once repeated here; mover plays mode m against mode 0. O: same, the defender plays mode m.
S: few men left; mover plays mode m. E: no game, fixed-depth searches, node counts and counters.
Fixed nodes and fresh hash per game, so equal modes give identical games and results are paired by position."""
import json, gzip, os, subprocess, sys, time, chess
eng, out, k, K, budget = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5])
MODES = {'R': [0, 1, 512, 1024], 'O': [0, 1], 'S': [0, 32, 256, 1024], 'E': [0, 4, 8, 128, 140, 32, 256]}
NODES, t0 = 40000, time.time()
class E:
    def __init__(s, m):
        s.p = subprocess.Popen([eng], stdin=-1, stdout=-1, text=True, bufsize=1, env={**os.environ, 'CORR': str(m)})
        s.w('setoption name Hash value 16')
    def w(s, t): s.p.stdin.write(t + '\n'); s.p.stdin.flush()
    def go(s, fen, mv, lim):
        s.w(f"position fen {fen} moves {' '.join(mv)}\ngo {lim}"); sc = 0; nodes = 0; c = {}
        while True:
            l = s.p.stdout.readline()
            if not l: sys.exit('engine died')
            if l.startswith('info depth') and ' score ' in l:
                x = l.split(); nodes = int(x[7])
                sc = int(x[5]) if x[4] == 'cp' else (30000 if x[5][0] != '-' else -30000)
            elif l.startswith('info string corr'): c = {a: int(b) for a, b in (t.split('=') for t in l.split()[3:]) if b != '0'}
            elif l.startswith('bestmove'): return l.split()[1], sc, nodes, c
def play(a, b, fen, mv):
    mv = list(mv); st = len(mv); bd = chess.Board(fen); seen = {}; key = bd._transposition_key
    seen[key()] = 1
    for m in mv: bd.push_uci(m); seen[key()] = seen.get(key(), 0) + 1
    me = bd.turn; e = [a, b]; a.w('ucinewgame'); b.w('ucinewgame'); res = dr = n = 0
    while True:
        if bd.is_checkmate(): return [0 if bd.turn == me else 1, n, 'mate']
        if bd.is_stalemate(): return [.5, n, 'stalemate']
        if bd.is_insufficient_material() or bd.halfmove_clock >= 100: return [.5, n, 'rule']
        if seen[key()] >= 3: return [.5, n, 'rep3']
        m, s, _, _ = e[n & 1].go(fen, mv, f'nodes {NODES}'); s = s if n % 2 == 0 else -s
        res = (max(res, 0) + 1 if s >= 600 else min(res, 0) - 1 if s <= -600 else 0)
        dr = dr + 1 if abs(s) <= 10 and st + n >= 66 else 0
        if abs(res) >= 6: return [1 if res > 0 else 0, n, 'resign']
        if dr >= 16: return [.5, n, 'draw']
        bd.push_uci(m); mv.append(m); seen[key()] = seen.get(key(), 0) + 1; n += 1
A = {m: E(m) for v in MODES.values() for m in v}; B = E(0)
with open(out, 'w') as f:
    for kind, src, gi, fen, mv in json.load(gzip.open(os.path.join(os.path.dirname(__file__), 'tasks.json.gz'), 'rt'))[k::K]:
        if time.time() - t0 > budget: print('budget reached'); break
        b = chess.Board(fen)
        for m in mv: b.push_uci(m)
        if b.is_game_over(claim_draw=False): continue
        r = {}
        for m in MODES[kind]:
            if kind == 'E':
                A[m].w('ucinewgame'); r[m] = A[m].go(fen, mv, 'depth 14')
            elif kind == 'O': r[m] = play(B, A[m], fen, mv); r[m][0] = 1 - r[m][0]
            else: r[m] = play(A[m], B, fen, mv)
        f.write(json.dumps({'k': kind, 'p': [src, gi], 'r': r}) + '\n'); f.flush()
for e in [B, *A.values()]: e.w('quit')
