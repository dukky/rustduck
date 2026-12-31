"""run.py NAME [LIMIT]: one engine at all positions, 4 processes, resumes. out/NAME.txt: id, move, score, nodes [, iterations depth:nodes:score:move:share:other]
NAME gap needs out/main.txt first (main's move at 100,000 nodes is left out of the search)."""
import gzip, json, multiprocessing as mp, os, subprocess, sys
H = os.path.expanduser('~/so/'); N = os.path.expanduser('~/obworker/src/Client/Networks/')
M = {'MCTS_NET': H + 'policy.mcn', 'MCTS_VNET': H + 'K186.bin', 'MCTS_QMODE': '1', 'MCTS_ROOTPUCT': '1', 'MCTS_NRESOLVE': '1', 'MCTS_NNUE_SCALE': '297', 'MCTS_VSPREAD': '1.0',
     'MCTS_VREF': '0.25', 'MCTS_PTEMP': '1.2', 'MCTS_XCLIP': '10', 'MCTS_EARLYSTOP': '0', 'MCTS_OVERHEAD': '0', 'MCTS_CONVERT': '0'}
CAREFUL = {'LmrTableDiv': 2500, 'SeeQuietMargin': 30, 'SeeCaptureMargin': 160, 'RfpDeepStep': 140, 'FutilityBase': 80, 'ProbcutMargin': 300, 'NmpEvalMargin': 40}
C = {'main': ('trace', 500000, {}, {}), 'gap': ('trace', 30000, {}, {}), 'noise': ('trace', 25000, {}, {'RUSTDUCK_ENOISE': '1'}), 'careful': ('trace', 25000, CAREFUL, {}),
     'hce': ('trace', 25000, {'UseNNUE': 'false'}, {}), 'rd10': ('rd10', 25000, {}, {}),
     'rel512c': ('e0cd', 25000, {'EvalFile': N + 'EF76AE29'}, {}), 'rel512c-100': ('e0cd', 100000, {'EvalFile': N + 'EF76AE29'}, {}), 'wide': ('e0cd', 25000, {'EvalFile': N + 'BCF4E71C'}, {}),
     'lc0kb64': ('e54', 25000, {'EvalFile': N + '4F704707'}, {}), 'lc0kb64-100': ('e54', 100000, {'EvalFile': N + '4F704707'}, {}), 'own60kb64': ('e54', 25000, {'EvalFile': N + 'FD2D6895'}, {}),
     'mcts': ('mcts', 12500, {}, M), 'plain': ('main', 100000, {}, {})}
class E:
    def __init__(s, name):
        b, s.n, o, env = C[name]
        s.p = subprocess.Popen([H + 'bin/' + b], stdin=-1, stdout=-1, stderr=subprocess.DEVNULL, text=True, env={**os.environ, **env})
        for k, v in [('Hash', 64)] + list(o.items()): s.w(f'setoption name {k} value {v}\n')
        s.w('isready\n')
        while (l := s.p.stdout.readline()).strip() != 'readyok':
            if not l or 'rror' in l: raise SystemExit(name + ' ' + l)
    def w(s, t): s.p.stdin.write(t); s.p.stdin.flush()
    def go(s, x, extra=''):
        s.w('ucinewgame\nposition fen ' + x['fen'] + (' moves ' + ' '.join(x['mv']) if x['mv'] else '') + f'\ngo nodes {s.n}{extra}\n'); it = []; sc = n = None
        while not (l := s.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('engine died at ' + x['id'])
            t = l.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i = t.index('score'); v = int(t[i + 2]); sc = v if t[i + 1] == 'cp' else (30000 - v if v > 0 else -30000 - v); n = t[t.index('nodes') + 1]
                if 'pv' in t: it.append([t[t.index('depth') + 1] if 'depth' in t else '0', n, str(sc), t[t.index('pv') + 1]])
            elif l.startswith('info string so ') and it: it[-1] += t[4:6]
        return l.split()[1], sc, n, it
def at(its, n):
    r = [q for q in its if int(q[1]) <= n]; return r[-1] if r else its[0]
def work(name, a, k, xs, q):
    e = E(name)
    if name == 'gap':
        from chesslib import Board
        first = {}
        for l in open('out/main.txt'):
            w = l.rstrip('\n').split('\t'); first[w[0]] = at([z.split(':') for z in w[4].split()], 100000)[3]
    for x in xs[a::k]:
        ex = ''
        if name == 'gap':
            b = Board(x['at']); ms = [m for m in map(b.uci, b.legal()) if m != first[x['id']]]
            if not ms: q.put(f"{x['id']}\t-\tNone\t0"); continue
            ex = ' searchmoves ' + ' '.join(ms)
        m, sc, n, it = e.go(x, ex)
        q.put(f"{x['id']}\t{m}\t{sc}\t{n}" + ('\t' + ' '.join(':'.join(z) for z in it) if name == 'main' else ''))
    q.put(None); e.p.kill()
if __name__ == '__main__':
    name = sys.argv[1]; lim = int(sys.argv[2]) if len(sys.argv) > 2 else 10**9; os.makedirs('out', exist_ok=True); f = f'out/{name}.txt'
    done = {l.split('\t')[0] for l in open(f)} if os.path.exists(f) else set()
    xs = [x for x in map(json.loads, gzip.open('pick.jsonl.gz', 'rt')) if x['id'] not in done]
    import random; random.Random(4).shuffle(xs); xs = xs[:lim]; q = mp.Queue(); K = int(os.environ.get('PROCS', 4))
    ps = [mp.Process(target=work, args=(name, a, K, xs, q)) for a in range(K)]; [p.start() for p in ps]; end = 0
    with open(f, 'a', buffering=1) as o:
        while end < K:
            try: r = q.get(timeout=300)
            except Exception:
                if any(p.exitcode for p in ps): raise SystemExit('a worker died')
                continue
            if r is None: end += 1
            else: o.write(r + '\n')
