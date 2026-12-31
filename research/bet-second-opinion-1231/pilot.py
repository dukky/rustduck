"""pilot.py PASS [LIMIT]: part B, 50,000 nodes. outb/PASS.txt: id, class, decisions of that class, index, what the search saw there, move of the plain search, six moves (default, cut, full with seed 1; the same with seed 2)."""
import gzip, json, multiprocessing as mp, os, random, subprocess, sys
B = os.path.expanduser('~/so/bin/pilot2' if os.environ.get('ARMS') else '~/so/bin/pilot'); ARMS = tuple(map(int, os.environ.get('ARMS', '0 1 2').split()))
class E:
    def __init__(s): s.p = subprocess.Popen([B], stdin=-1, stdout=-1, text=True); s.w('setoption name Hash value 16\n')
    def w(s, t): s.p.stdin.write(t); s.p.stdin.flush()
    def go(s, x, c, i, arm, seed):
        s.w('ucinewgame\nposition fen ' + x['fen'] + (' moves ' + ' '.join(x['mv']) if x['mv'] else '') + f'\nso {c} {i} {arm} {seed}\ngo nodes 50000\n'); n = f = None
        while not (l := s.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('died')
            if l.startswith('info string socount'): n = list(map(int, l.split()[3:]))
            elif l.startswith('info string sofire'): f = ' '.join(l.split()[3:])
        return l.split()[1], n, f
def work(a, k, xs, ps, q):
    e = E()
    for j, x in xs[a::k]:
        r = random.Random(f'{ps} {x["id"]}'); m0, n, _ = e.go(x, 0, 0, 9, 0)
        for c in ((0, 2), (1, 3))[(j + ps) % 2]:
            if not n[c]: continue
            i = r.randrange(n[c]); o = [e.go(x, c, i, arm, seed) for seed in (1, 2) for arm in ARMS]
            if len({z[2] for z in o}) != 1 or o[0][2] is None: raise SystemExit(f'not the same state {x["id"]} {[z[2] for z in o]}')
            q.put(f"{x['id']}\t{c}\t{n[c]}\t{i}\t{o[0][2]}\t{m0}\t" + '\t'.join(z[0] for z in o))
        q.put('+' + x['id'])
    q.put(None); e.p.kill()
if __name__ == '__main__':
    ps = int(sys.argv[1]); os.makedirs('outb', exist_ok=True); f = f'outb/{ps}.txt'; g = f'outb/{ps}.done'
    done = set(open(g).read().split('\n')) if os.path.exists(g) else set()
    xs = [(j, x) for j, x in enumerate(map(json.loads, gzip.open('pick.jsonl.gz', 'rt'))) if x['id'] not in done]
    random.Random(9).shuffle(xs); xs = xs[:int(sys.argv[2]) if len(sys.argv) > 2 else None]; q = mp.Queue(); K = int(os.environ.get('PROCS', 4)); ps_ = [mp.Process(target=work, args=(a, K, xs, ps, q)) for a in range(K)]; [p.start() for p in ps_]; end = 0
    with open(f, 'a', buffering=1) as o, open(g, 'a', buffering=1) as d:
        while end < K:
            try: r = q.get(timeout=300)
            except Exception:
                if any(p.exitcode for p in ps_): raise SystemExit('a worker died')
                continue
            if r is None: end += 1
            elif r[0] == '+' : d.write(r[1:] + '\n')
            else: o.write(r + '\n')
