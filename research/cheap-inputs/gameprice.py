"""gameprice.py ROUNDS NODES POSITIONS BASE NAME...: cpu time of searches in positions from whole games, engines bin/NAME against bin/BASE on one core. Every engine stays alive; in each round each position
goes to all engines in turn, in random order, after a cleared hash. All must search the same nodes and give the same move. Times are the process's own, in ns from schedstat.
Prints percent over the base: mean of the rounds' ratios of summed times, +- 95% from their spread."""
import glob, os, random, re, subprocess, sys
rounds, nodes, pos, names = int(sys.argv[1]), sys.argv[2], [l.strip() for l in open(sys.argv[3]) if l.strip()], sys.argv[4:]
class E:
    def __init__(s, n):
        s.p = subprocess.Popen(['taskset', '-c', '2', 'bin/' + n], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True); s.say('setoption name Hash value 16')
    def say(s, x): s.p.stdin.write(x + '\n'); s.p.stdin.flush()
    def until(s, w):
        last = ''
        while True:
            l = s.p.stdout.readline(); assert l, 'engine died'
            if l.startswith(w): return last, l
            if l.startswith('info') and ' nodes ' in l: last = l
    def ns(s): return sum(int(open(f).read().split()[0]) for f in glob.glob(f'/proc/{s.p.pid}/task/*/schedstat'))
    def go(s, p):
        s.say('ucinewgame'); s.say(p); s.say('isready'); s.until('readyok'); a = s.ns(); s.say('go nodes ' + nodes); i, b = s.until('bestmove'); t = s.ns() - a
        return t, (re.search(r' nodes (\d+)', i).group(1), b.split()[1])
e = {n: E(n) for n in names}; random.seed(1); R = []
for r in range(rounds + 1):
    t = dict.fromkeys(names, 0)
    for p in pos:
        want = None
        for n in random.sample(names, len(names)):
            x, g = e[n].go(p); t[n] += x; want = want or g; assert g == want, (n, p, g, want)
    if r: R.append(t)                                   # the first round warms up
print(f'{len(pos)} positions, {nodes} nodes, {rounds} rounds, base {sum(t[names[0]] for t in R) / len(R) / 1e9:.2f} s a round')
for n in names[1:]:
    q = [100 * t[n] / t[names[0]] - 100 for t in R]; m = sum(q) / len(q); sd = (sum((x - m) ** 2 for x in q) / (len(q) - 1)) ** .5
    print(f'{n:14s} {m:+.2f}% +- {2.1 * sd / len(q) ** .5:.2f}', flush=True)
