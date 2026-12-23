import subprocess, re, time
class E:
    """A UCI engine; go() returns the best move, wall ms and the trajectory [depth, score, nodes, ms, first pv move]."""
    def __init__(s, cmd, opts):
        s.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1)
        s.w('uci'); s.until('uciok')
        for k, v in opts.items(): s.w(f'setoption name {k} value {v}')
        s.ready()
    def w(s, x): s.p.stdin.write(x + '\n'); s.p.stdin.flush()
    def until(s, t):
        o = []
        while True:
            l = s.p.stdout.readline()
            if not l: raise EOFError('engine died')
            o.append(l)
            if l.startswith(t): return o
    def ready(s): s.w('isready'); s.until('readyok')
    def new(s): s.w('ucinewgame'); s.ready()
    def go(s, fen, moves, go):
        s.w(f'position fen {fen} moves {moves}' if moves else f'position fen {fen}'); t = time.perf_counter(); s.w('go ' + go)
        o = s.until('bestmove'); ms = (time.perf_counter() - t) * 1000; it = []
        for l in o:
            m = re.search(r'\bdepth (\d+)', l); c = re.search(r'score (cp|mate) (-?\d+)', l)
            if not m or not c or 'bound' in l: continue
            g = lambda k: (re.search(rf'\b{k} (\S+)', l) or [0, '0'])[1]
            v = int(c[2]); v = v if c[1] == 'cp' else (30000 if v > 0 else -30000)
            w = re.search(r'wdl (\d+) (\d+) (\d+)', l)
            it.append([int(m[1]), v, int(g('nodes')), int(g('time')), g('pv')] + ([[int(x) for x in w.groups()], int(g('multipv'))] if w else []))
        return o[-1].split()[1], ms, it
