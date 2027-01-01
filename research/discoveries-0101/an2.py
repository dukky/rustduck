"""an2.py DIR: second test, the leaves the normal search used against random positions of the same iteration."""
import glob, json, math, random, sys
from collections import defaultdict, Counter
D = sys.argv[1] + '/'; sc = json.load(open(D + 'judge-scales.json')); div = [sc['plentychess-8.0.0'], sc['obsidian-16.0']]; V = {}
for l in open(D + 'judged.txt'):
    f = l.rstrip('\n').split('\t')
    if 'None' not in f: V[f[0]] = sum(1 / (1 + math.exp(max(-40, min(40, int(x) / d)))) for x, d in zip(f[1:], div)) / 2
rows = []
for f in sorted(glob.glob(D + 'a?.txt')):
    for l in open(f):
        k, kind, r = l.rstrip('\n').split('\t'); d = dict(w.split('=', 1) for w in r.split()); d['k'] = k; d['g'] = k.split('|')[0]; rows.append(d)
mv = lambda d, n: d[n].split(':')[0] if d.get(n, '-') != '-' else d['A']
mean = lambda v: sum(v) / len(v) if v else 0
def gain(d, n):
    a, b = V.get(d['k'] + '|' + d['A']), V.get(d['k'] + '|' + mv(d, n)); return None if a is None or b is None else 100 * (b - a)
forms = ['key', 'd4', 'd8', 'head']; names = ['T', 'Skey25', 'Skey300', 'Slabel', 'R0key25', 'R0key300', 'R0label'] + [s + f for s in ('S', 'R0', 'R1', 'R2', 'R3') for f in forms]
tot = len(rows); rows = [d for d in rows if all(gain(d, n) is not None for n in names + ['B'])]
print(len(rows), 'of', tot, 'selected roots with every choice judged; zero shift same', round(mean([mv(d, 'zero') == d['A'] for d in rows]), 3))
print('sources (1 evaluation, 3 futility):', Counter((d.get('k0', 'none').split(':')[0], d.get('k1', 'none').split(':')[0]) for d in rows).most_common(5), '; leaves found', Counter(d['Sn'] for d in rows), 'random', Counter(d['R0n'] for d in rows))
for d in rows: d['G'] = {n: gain(d, n) for n in names + ['B']}
def boot(fn, n=2000):
    c = defaultdict(list)
    for r in rows: c[r['g']].append(r)
    c = list(c.values()); R = random.Random(7); v = sorted(fn([r for g in R.choices(c, k=len(c)) for r in g]) for _ in range(n)); return v[int(.025 * n)], v[int(.975 * n) - 1]
def show(nm, fn): lo, hi = boot(fn); print(f'  {nm:42s} {fn(rows):7.2f} [{lo:.2f}, {hi:.2f}]')
g = lambda ns: lambda r: mean([mean([d['G'][n] for n in ns]) for d in r])
p = lambda ns: round(mean([mean([mv(d, n) == d['B'] for n in ns]) for d in rows]), 3)
four = lambda f: [f'R{i}{f}' for i in range(4)]
show('value of B over A', g(['B'])); show(f'root push, plays B {p(["T"])}', g(['T']))
for f, r in [(f, four(f)) for f in forms] + [('key25', ['R0key25']), ('key300', ['R0key300']), ('label', ['R0label'])]:
    show(f'S {f}, plays B {p(["S" + f])}', g(['S' + f])); show(f'random {f}, plays B {p(r)}', g(r))
    show(f'SHARE {f}, % of the root push', lambda x, f=f, r=r: 100 * (g(['S' + f])(x) - g(r)(x)) / (g(['T'])(x) or 1))
full = [d for d in rows if d['Sn'] == '2' and all(d[f'R{i}n'] == '2' for i in range(4))]
print(f'  only the {len(full)} roots with both leaves and all random ones found:', {f: round(100 * (g(['S' + f])(full) - g(four(f))(full)) / (g(['T'])(full) or 1), 1) for f in forms})
for n in ('S', 'R0'):
    for j, sg, t in ((0, -1, 'A overrated'), (1, 1, 'B underrated')):
        w = sorted(sg * int(d[f'{n}err{j}']) for d in rows if f'{n}err{j}' in d)
        if w: print(f'  {n} {t}: median {w[len(w)//2]}, quartiles {w[len(w)//4]} {w[3*len(w)//4]}, >=25 {mean([x >= 25 for x in w]):.2f}, <=-25 {mean([x <= -25 for x in w]):.2f}')
