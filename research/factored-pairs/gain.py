"""gain.py SEED MILLIONS BASE ARM...: gain of each arm over BASE in percent of its loss on H, H3, V, with 95% by bootstrap over groups of 8,192 neighbouring
positions (as research/net-pairs/gain.py), and the share of the gain of `old:flat` over `old:base` (seed 1) with its interval; then gain by men on H3.
An interval speaks for the positions only, not for the luck of a training. Draws are the same for all arms, so that differences are paired."""
import array, random, sys
s, m, base, arms = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
def load(a, k):
    v = array.array('d', open(f"blocks/{a.replace(':', '-')}-s{s}-{m}.{k}", 'rb').read()); return [sum(v[i:i + 16]) for i in range(0, len(v), 16)]
def ci(z): z = sorted(z); return f'[{z[25]:+.2f}, {z[974]:+.2f}]'
import os
for k in ('H', 'H3', 'V', 'H8'):
    if not os.path.exists(f"blocks/{base.replace(':', '-')}-s{s}-{m}.{k}"): continue
    L = {a: load(a, k) for a in [base] + arms}; n = len(L[base]); r = random.Random(1); D = [[r.randrange(n) for _ in range(n)] for _ in range(1000)]
    B = {a: [sum(x[j] for j in d) for d in D] for a, x in L.items()}; g = {a: 100 * (1 - sum(L[a]) / sum(L[base])) for a in arms}
    G = {a: [100 * (1 - y / x) for x, y in zip(B[base], B[a])] for a in arms}
    for a in arms:
        o = f'{k:2} {a:8} {g[a]:+.2f}% {ci(G[a])}'
        if 'old:flat' in arms: o += f"  share of the pairs' gain {100 * g[a] / g['old:flat']:.0f}% {ci([100 * x / y for x, y in zip(G[a], G['old:flat'])])}"
        for d in ('w288', 'lin1' + a[4:]):
            if a.startswith('fac') and d in arms: o += f'  over {d} {g[a] - g[d]:+.2f} {ci([x - y for x, y in zip(G[a], G[d])])}'
        print(o)
T = {l.split('\t')[0]: [float(x) for x in l.split('\t')[7:10]] for l in open('results.tsv') if l.split('\t')[1:3] == [s, m]}
print('H3 by men    3-12   13-24   25-32')
for a in arms: print(f'{a:10}', *(f'{100 * (1 - y / x):+6.2f}%' for x, y in zip(T[base], T[a])))
