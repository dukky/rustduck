"""arms.py POSITIONS OUTDIR NODES ARM...: every arm's move at every position. ARM: name:uses[:Option=v,...][:seed]. Four processes at a time."""
import sys, subprocess, os
from concurrent.futures import ThreadPoolExecutor
P = [l.rstrip('\n').split(';') for l in open(sys.argv[1])]; out, nodes = sys.argv[2], sys.argv[3]; os.makedirs(out, exist_ok=True)
def run(a):
    name, uses, *r = a.split(':'); opts = [o for o in (r[0].split(',') if r else []) if o]; seed = r[1] if len(r) > 1 else None
    if os.path.exists(f'{out}/{name}.done'): return
    p = subprocess.Popen([os.environ.get('BIN', './two-bin')], stdin=-1, stdout=-1, text=True, env={**os.environ, **({'RUSTDUCK_ZSEED': seed, 'RUSTDUCK_JITTER': seed} if seed else {})})
    w = lambda s: (p.stdin.write(s), p.stdin.flush())
    w(f'setoption name Hash value 16\nsetoption name Uses value {uses}\n' + ''.join('setoption name %s value %s\n' % tuple(o.split('=')) for o in opts))
    with open(f'{out}/{name}.txt', 'w') as f:
        for q in P:
            w(f'ucinewgame\nposition fen {q[4]}' + (f' moves {q[5]}' if q[5] else '') + f'\ngo nodes {nodes}\n'); s = None
            while not (l := p.stdout.readline()).startswith('bestmove'):
                if not l: raise SystemExit(f'{name} died')
                t = l.split()
                if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t: i = t.index('score'); s = t[i + 1] + t[i + 2]
            f.write(f'{q[0]} {l.split()[1]} {s}\n')
    w('quit\n'); open(f'{out}/{name}.done', 'w').close()
with ThreadPoolExecutor(4) as ex: list(ex.map(run, sys.argv[4:]))
