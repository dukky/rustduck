"""eng.py: UCI engines by pipe. val(fen, nodes, move) -> (cp from the side to move of fen, mates +-30000, best move, line)."""
import subprocess
B = {'m': './bin/main', 'p': '../netgain/judges/p/plenty', 'o': '../netgain/judges/o/obsidian'}
class E:
    def __init__(s, k, h=16):
        s.p = subprocess.Popen([B[k]], stdin=-1, stdout=-1, text=True); s.w(f'uci\nsetoption name Hash value {h}\nsetoption name Threads value 1\n')
    def w(s, t): s.p.stdin.write(t); s.p.stdin.flush()
    def val(s, fen, n, mv=''):
        s.w(f'ucinewgame\nposition fen {fen}' + (f' moves {mv}' if mv else '') + f'\ngo nodes {n}\n'); c = None; pv = ''
        while not (l := s.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('engine died')
            t = l.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i = t.index('score'); v = int(t[i + 2]); c = v if t[i + 1] == 'cp' else (30000 if v > 0 else -30000)
                if 'pv' in t: pv = ' '.join(t[t.index('pv') + 1:][:12])
        g = -1 if mv else 1; b = l.split()[1]
        if c is None: c = 0
        return c * g, b, pv
