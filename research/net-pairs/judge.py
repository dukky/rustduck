"""judge.py WIDTH MILLIONS SEED BASE ARM...: gain of each arm over BASE in percent, on H8 and on V = val-g13 and val-g19 together (and each alone), with 95% from blocks of 8,192 neighbouring positions.
Works out with the nets what is missing. T: threads; TR: the trainer."""
import array, os, random, re, subprocess, sys
import importlib.util
w, m, s, base, arms = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:]; T = os.path.expanduser(os.environ['TR'])
src = open('arms.py').read(); h = int(w); env = {'os': os, 're': re, 'D': 'data', 'h': h}; exec(src[src.index('def args(a):'):src.index('done = {')], env)
SETS = {'H': 'H8.bin', '13': 'val-g13.bin', '19': 'val-g19.bin'}
def load(a, k):
    n = f"{a.replace('/', '_').replace(':', '-')}-s{s}-h{w}-{m}"; f = f'blocks/{n}.j{k}'
    if not os.path.exists(f):
        r = subprocess.run([T, 'eval', '--net', f'nets/{n}.e1.bin', '--val', 'data/' + SETS[k], '--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--best-scale', '--blocks', f, '--threads', os.environ.get('T', '4')] + env['args'](a), capture_output=True, text=True)
        if r.returncode: sys.exit(f'FAILED {n}: {r.stderr[-300:]}')
    v = array.array('d', open(f, 'rb').read()); return [sum(v[i:i + 16]) for i in range(0, len(v), 16)], os.path.getsize('data/' + SETS[k]) // 32
def gain(x, y):
    n = len(x); r = random.Random(1); z = []
    for _ in range(1000): i = [r.randrange(n) for _ in range(n)]; p = sum(x[j] for j in i); z.append(100 * (p - sum(y[j] for j in i)) / p)
    z.sort(); return f'{100 * (sum(x) - sum(y)) / sum(x):+.2f} [{z[25]:+.2f}, {z[974]:+.2f}]'
for a in arms:
    o = {k: (load(base, k)[0], load(a, k)[0]) for k in SETS}; v = [o['13'][j] + o['19'][j] for j in (0, 1)]
    print(f"{a}: H {gain(*o['H'])}  V {gain(*v)}  (g13 {gain(*o['13'])}, g19 {gain(*o['19'])})", flush=True)
