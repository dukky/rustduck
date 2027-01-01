"""stage2.py run|need|report: part B, second stage. Every decision of passes 1 and 2 that changed the final move in any of its four comparisons, and 900 of the others at random, again with ten fresh seeds."""
import multiprocessing as mp, gzip, json, os, random, sys
mode = sys.argv[1]; S = range(3, 13); f = 'outb/stage2.txt'
D = [l.rstrip('\n').split('\t') for p in '12' for l in open(f'outb/{p}.txt')]
fl = lambda w: w[7] != w[6] or w[8] != w[6] or w[10] != w[9] or w[11] != w[9]
if mode == 'run':
    from pilot import E
    def work(a, todo, q):
        e = E()
        for w in todo[a::4]:
            r = [e.go(X[w[0]], int(w[1]), int(w[3]), arm, s)[0] for s in S for arm in (0, 1, 2)]; q.put('\t'.join(w[:5] + [str(int(fl(w)))] + r))
        q.put(None); e.p.kill()
    X = {x['id']: x for x in map(json.loads, gzip.open('pick.jsonl.gz', 'rt'))}; a = [w for w in D if fl(w)]; b = [w for w in D if not fl(w)]; todo = a + random.Random(6).sample(b, 900); print(len(a), 'with an effect of', len(D)); random.Random(7).shuffle(todo)
    q = mp.Queue(); ps = [mp.Process(target=work, args=(k, todo, q)) for k in range(4)]; [p.start() for p in ps]; end = 0
    with open(f, 'w', buffering=1) as o:
        while end < 4:
            r = q.get(timeout=900)
            if r is None: end += 1
            else: o.write(r + '\n')
    sys.exit()
import numpy as np
sys.argv = ['an.py']
import an
from an import V
R = [l.rstrip('\n').split('\t') for l in open(f)]
if mode == 'need':
    from chesslib import Board
    at = {x['id']: x['at'] for x in an.X}; r = set(); end = json.load(open('ends.json'))
    for w in R:
        for m in set(w[6:]):
            k = w[0] + '|' + m
            if len(set(w[6:])) < 2 or k in V: continue
            b = Board(at[w[0]]); b.make(b.from_uci(m))
            if b.legal(): r.add(w[0] + '\t' + m + '\n')
            else: end[k] = 1. if b.in_check() else .5
    json.dump(end, open('ends.json', 'w')); open('need.txt', 'w').writelines(sorted(r)); print(len(r), 'to judge'); sys.exit()
val = lambda i, m: 100 * np.mean(V[i + '|' + m])
v = np.array([[0.] * 30 if len(set(w[6:])) == 1 else [val(w[0], m) for m in w[6:]] for w in R]).reshape(-1, 10, 3); mvs = np.array([w[6:] for w in R]).reshape(-1, 10, 3)
c = np.array([int(w[1]) for w in R]); N = np.array([float(w[2]) for w in R]); flag = np.array([int(w[5]) for w in R]); cls = np.array([int(w[1]) for w in D]); fD = np.array([fl(w) for w in D])
e = v[:, :, 1:] - v[:, :, :1]; n = len(v)
sh = np.array([(cls[~fD] == k).sum() / max(1, ((c == k) & (flag == 0)).sum()) for k in range(4)]); W = np.where(flag == 1, 1., sh[c])   # each row stands for W decisions of the passes
k = np.arange(n)
def choose(a, b): m = a.mean(1); z = np.where(m.max(1) > m[:, 0] + 1e-9, m.argmax(1), 0); return b.mean(1)[k, z] - b.mean(1)[:, 0]
cross = np.mean([(choose(v[:, p[:5]], v[:, p[5:]]) + choose(v[:, p[5:]], v[:, p[:5]])) / 2 for p in (np.random.default_rng(r).permutation(10) for r in range(20))], 0)
x = e.sum(1); rep = (x * x - (e * e).sum(1)) / 90; var = (e * e).mean(1); chg = (mvs[:, :, 1:] != mvs[:, :, :1]).mean(1)
def ci(z, s):
    t = W[s].sum(); m = (W[s] * z[s]).sum() / t; se = ((W[s] * (z[s] - m)) ** 2).sum() ** .5 / t; return m, m - 1.96 * se, m + 1.96 * se
g = lambda t, q=1: f'{t[0] * q:+.5f} [{t[1] * q:+.5f}, {t[2] * q:+.5f}]'
print(n, 'decisions,', flag.sum(), 'with an effect before; change rate with fresh seeds, per cent: before yes', (100 * chg[flag == 1].mean(0)).round(2), 'before no', (100 * chg[flag == 0].mean(0)).round(2))
print('of those with an effect before, share that change the move in k of 10 fresh seeds (either arm):', np.bincount((mvs[:, :, 1:] != mvs[:, :, :1]).any(2)[flag == 1].sum(1), minlength=11).tolist())
up = lo = mid = 0
for q in (0, 1, 2, 3, None):
    s = np.ones(n, bool) if q is None else c == q; nm = 'all' if q is None else ['3-4', '5-6', '7-8', '9+'][q]
    print(f'class {nm} ({s.sum()}): reproducible variance cut {g(ci(rep[:, 0], s))} of {ci(var[:, 0], s)[0]:.4f}, full {g(ci(rep[:, 1], s))} of {ci(var[:, 1], s)[0]:.4f}; prize known beforehand {g(ci(cross, s))}' + ('' if q is None else f'; times decisions per search {g(ci(cross * N, s))}'))
