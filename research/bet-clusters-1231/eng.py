"""eng.py: UCI engines by pipe and scores. go(fen, nodes, move) -> (cp for the side to move in fen, best move)."""
import subprocess, math
B = {'f': './bin/main', 'p': './bin/plenty', 'o': './bin/obsidian', 'v': './bin/v11'}; K = 142
sg = lambda x: 1 / (1 + math.exp(-max(-40, min(40, x))))
es = lambda c: sg(c / K)
ej = lambda q: (sg(q[0] / 82) + sg(q[1] / 88)) / 2
class E:
    def __init__(s, k='f', h=16):
        s.p = subprocess.Popen([B[k]], stdin=-1, stdout=-1, text=True); s.w(f'uci\nsetoption name Hash value {h}\nsetoption name Threads value 1\n'); s.n = 0
    def w(s, t): s.p.stdin.write(t); s.p.stdin.flush()
    def go(s, fen, n, mv=''):
        s.w(f'ucinewgame\nposition fen {fen}' + (f' moves {mv}' if mv else '') + f'\ngo nodes {n}\n'); c = 0; s.n += n
        while not (l := s.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('engine died')
            t = l.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t: i = t.index('score'); v = int(t[i + 2]); c = max(-3000, min(3000, v)) if t[i + 1] == 'cp' else (3000 if v > 0 else -3000)
        return (-c if mv else c), l.split()[1]
