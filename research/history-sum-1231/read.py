"""read.py OUT NAMES(comma): first-move cut rate among quiets of each set and its difference from the first set, points, 95% by game; threshold of the reduction."""
import sys, glob, random, collections
import numpy as np
names = ['search'] + sys.argv[2].split(','); K = len(names); G = []; H = collections.defaultdict(collections.Counter); late = {}
rnd = random.Random(7); miss = tot = 0
for f in sorted(glob.glob(sys.argv[1] + '.?')):
    last = {}
    for l in open(f):
        w = l.split()
        if w[0] == 'G': G.append([]); continue
        if w[0] == 'L': late[f] = (int(w[1]), int(w[2])); continue
        if w[0] == 'H': last[int(w[1])] = {int(a): int(b) for a, b in (x.split(':') for x in w[2:])}; continue
        d, cn, wt, oc = map(int, w[1:5]); pick = list(map(int, w[5].split(','))); ok = list(map(int, w[7].split(','))); tot += 1
        if any(x > 1 for x in ok): miss += 1; continue
        top = [] if w[6] == '-' else list(map(int, w[6].split(',')))
        r = [ok[x] for x in pick]; best = r[1]; told = rnd.random() < .2
        planted = int(any(ok[x] for x in top)) if top and told else best      # told the answer at a fifth of a quarter of the nodes
        c3 = (int(any(ok[x] for x in top)), best) if top else None
        if oc or any(r): G[-1].append((wt, d, cn, r + [planted], c3, oc == 1))
    for a, c in last.items(): H[a].update(c)
print(len(G), 'games', sum(map(len, G)), 'nodes with a cut;', miss, 'of', tot, 'left out (copy ran out of nodes)')
names.append('planted'); K += 1; B = np.random.default_rng(1).integers(0, len(G), (2000, len(G)))
def table(sel, title):
    W = np.array([sum(x[0] for x in g if sel(x)) for g in G], float); R = np.array([[sum(x[0] * x[3][k] for x in g if sel(x)) for k in range(K)] for g in G], float).reshape(len(G), K)
    if W.sum() == 0: return
    wb = W[B].sum(1); rb = np.array([R[B, k].sum(1) / wb for k in range(K)]) * 100; m = 100 * R.sum(0) / W.sum(); print(f'\n{title}: {sum(sel(x) for g in G for x in g)} nodes')
    for k in range(K):
        lo, hi = np.percentile(rb[k] - rb[1], [2.5, 97.5]); print(f'  {names[k]:14s} {m[k]:6.2f}  {m[k] - m[1]:+5.2f} [{lo:+.2f}, {hi:+.2f}]')
table(lambda x: 1, 'all nodes'); table(lambda x: x[1] <= 2, 'depth 1-2'); table(lambda x: 3 <= x[1] <= 5, 'depth 3-5'); table(lambda x: x[1] >= 6, 'depth 6+'); table(lambda x: x[2], 'expected cut nodes')
T = [(x[0], *x[4]) for g in G for x in g if x[4]]; s = sum(t[0] for t in T); print(f'\nwhere the first three were tried ({len(T)}): one of them cuts {100 * sum(t[0] * t[1] for t in T) / s:.1f}%, the first {100 * sum(t[0] * t[2] for t in T) / s:.1f}%; so planted should show {20 * .25 * sum(t[0] * (t[1] - t[2]) for t in T) / s:+.2f}')
a, b = (sum(v[i] for v in late.values()) for i in (0, 1)); print(f'late quiets favoured today: {100 * a / b:.1f}%')
for k in sorted(H):
    n = sum(H[k].values()); c = 0
    for q in sorted(H[k], reverse=True):
        c += H[k][q]
        if c >= n * a / b: break
    print(f'  {names[k + 1]:14s} threshold {q * 256 - 49152}')
