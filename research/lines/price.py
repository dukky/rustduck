"""price.py ROUNDS CPU BASE NAME...: cpu time of bin/NAME against bin/BASE, 60 positions from whole games (g60.txt), 30,000 nodes each, engines in
random order in each round; every answer must be the same. Median of the rounds' ratios, 95% by resampling rounds."""
import os, random, re, resource, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__))
rounds, cpu, names = int(sys.argv[1]), sys.argv[2], sys.argv[3:]
fens = [l.strip() for l in open(here + '/g60.txt') if l.strip()]
inp = 'setoption name Hash value 16\nisready\n' + ''.join(f'ucinewgame\nposition fen {f}\ngo nodes {os.environ.get("NODES", "30000")}\nisready\n' for f in fens)
t, want = {n: [] for n in names}, None
def one(n):
    global want
    p = subprocess.Popen(['taskset', '-c', cpu, 'bin/' + n], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    a = resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime
    got = []
    p.stdin.write('setoption name Hash value 16\nisready\n')
    while p.stdout.readline().strip() != 'readyok': pass
    for f in fens:
        p.stdin.write(f'ucinewgame\nposition fen {f}\ngo nodes {os.environ.get("NODES", "30000")}\n')
        last = ''
        while True:
            l = p.stdout.readline()
            if l.startswith('bestmove'): break
            if ' score ' in l: last = re.sub(r' (nps|time|hashfull) \d+', '', l)
        got.append(last + l)
    p.stdin.write('quit\n'); p.stdin.close(); p.wait()
    if want is None: want = got
    assert got == want, (n, [(a, b) for a, b in zip(got, want) if a != b][:1])
    return resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime - a
for n in names: one(n)
random.seed(1)
for r in range(rounds):
    for n in random.sample(names, len(names)): t[n].append(one(n))
med = lambda v: sorted(v)[len(v) // 2]
print('rounds', rounds, 'base s', round(med(t[names[0]]), 3))
for n in names[1:]:
    q = [a / b for a, b in zip(t[n], t[names[0]])]
    b = sorted(med(random.choices(q, k=len(q))) for _ in range(2000))
    print(f'{n:14s} {100 * med(q) - 100:+.2f}%  [{100 * b[50] - 100:+.2f}, {100 * b[1950] - 100:+.2f}]   least {100 * min(t[n]) / min(t[names[0]]) - 100:+.2f}%', flush=True)
