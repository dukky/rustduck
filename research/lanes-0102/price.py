"""price.py ROUNDS DEPTH BASE NAME...: cpu time of `bench DEPTH` of bin/NAME against bin/BASE on one core, arms in random order in each round.
Prints median of the rounds' ratios with a 95% bootstrap interval. Refuses if the node counts differ."""
import os, random, re, resource, subprocess, sys
rounds, depth, names = int(sys.argv[1]), sys.argv[2], sys.argv[3:]
t, nodes = {n: [] for n in names}, {}
def one(n):
    a = resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime
    o = subprocess.run(['taskset', '-c', os.environ.get('CPU', '2'), 'bin/' + n], input=f'bench {depth}\n', capture_output=True, text=True)
    m = int(re.search(r'Nodes searched\s*:\s*(\d+)', o.stdout + o.stderr).group(1))
    assert nodes.setdefault('n', m) == m, (n, m, nodes)
    return resource.getrusage(resource.RUSAGE_CHILDREN).ru_utime - a
for n in names: one(n)
random.seed(1)
for r in range(rounds):
    for n in random.sample(names, len(names)): t[n].append(one(n))
med = lambda v: sorted(v)[len(v) // 2]
print('nodes', nodes['n'], 'rounds', rounds, 'base s', round(med(t[names[0]]), 3))
for n in names[1:]:
    q = [a / b for a, b in zip(t[n], t[names[0]])]
    b = sorted(med(random.choices(q, k=len(q))) for _ in range(2000))
    print(f'{n:12s} {100 * med(q) - 100:+.2f}%  [{100 * b[50] - 100:+.2f}, {100 * b[1950] - 100:+.2f}]', flush=True)
