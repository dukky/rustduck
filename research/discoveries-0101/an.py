"""an.py DIR: the decisive test. Gains in expected points out of 100 over the short search's own choice; intervals by game."""
import glob, json, math, random, re, sys
from collections import defaultdict
D = sys.argv[1] + '/'
sc = json.load(open(D + 'judge-scales.json')); div = [sc['plentychess-8.0.0'], sc['obsidian-16.0']]
V, V2 = {}, {}
for l in open(D + 'judged.txt'):
    f = l.rstrip('\n').split('\t')
    if 'None' in f: continue
    p = [1 / (1 + math.exp(max(-40, min(40, int(x) / d)))) for x, d in zip(f[1:], div)]
    V[f[0]], V2[f[0]] = sum(p) / 2, p
G = defaultdict(list)
for f in sorted(glob.glob(D + 'a?.txt')):
    for l in open(f):
        k, kind, r = l.rstrip('\n').split('\t'); d = dict(w.split('=') for w in r.split()); d['k'] = k; d['g'] = k.split('|')[0]; G[kind].append(d)
mv = lambda d, n: d[n].split(':')[0] if d.get(n, '-') != '-' else d['A']
def gain(d, n):
    a, b = V.get(d['k'] + '|' + d['A']), V.get(d['k'] + '|' + mv(d, n)); return None if a is None or b is None else 100 * (b - a)
def boot(rows, fn, n=1000):
    c = defaultdict(list)
    for r in rows: c[r['g']].append(r)
    c = list(c.values()); R = random.Random(7); v = sorted(x for x in (fn([r for g in R.choices(c, k=len(c)) for r in g]) for _ in range(n)) if x is not None)
    return v[int(.025 * len(v))], v[int(.975 * len(v)) - 1]
def show(name, rows, fn, pct=1): x = fn(rows); lo, hi = boot(rows, fn); print(f'  {name:34s} {x*pct:7.2f} [{lo*pct:.2f}, {hi*pct:.2f}]'); return x
def mean(v): v = [x for x in v if x is not None]; return sum(v) / len(v) if v else 0
def gains(d, ns):
    v = [x for x in (gain(d, n) for n in ns) if x is not None]; return sum(v) / len(v) if v else None
def G1(ns): return lambda rows: mean([gains(d, ns) for d in rows])
def B1(ns): return lambda rows: mean([mean([float(mv(d, n) == d['B']) for n in ns]) for d in rows])
R4 = [f'R100.{j}' for j in range(4)]; H4 = [f'HR100.{j}' for j in range(4)]; N2 = ['NR100.0', 'NR100.1']
for kind, rows in [('rise', G['rise']), ('fall', G['fall']), ('flat', G['flat'])]:
    if not rows: continue
    print(f'\n== {kind}: {len(rows)} roots; zero shift same choice {mean([mv(d, "zero") == d["A"] for d in rows]):.3f}')
    x = [d[n].split(':') for d in rows for n in ('ra', 'rb') if d.get(n, 'fail') != 'fail']
    print('  replays done', len(x) / 2 / len(rows), 'leaf is an evaluation', mean([int(r[1]) for r in x]), 'source value = score among them', mean([int(r[2]) for r in x if r[1] == '1']))
    both = [d for d in rows if all(d.get(n, 'fail') != 'fail' and d[n].split(':')[1] == '1' for n in ('ra', 'rb'))]
    print('  choices without a judge', sum(gain(d, n) is None for d in rows for n in ['B', 'T100', 'P100', 'S100', 'H100'] + R4 + H4))
    print('  both leaves', len(both) / len(rows), '; replay already has B at least level', mean([int(d['rb'].split(':')[0]) >= int(d['ra'].split(':')[0]) for d in both]))
    show('value of B over A', rows, G1(['B']))
    for nm, ns in [('P50', ['P50']), ('P100', ['P100']), ('P200', ['P200']), ('P400', ['P400']), ('R50', ['R50.0']), ('R100', R4), ('R200', ['R200.0']), ('R400', ['R400.0']), ('S100 (leaves in the search)', ['S100']),
                   ('H100', ['H100']), ('HR100', H4), ('H200', ['H200']), ('HR200', ['HR200.0']), ('N100', ['N100']), ('NR100', N2), ('T50', ['T50']), ('T100', ['T100']), ('T200', ['T200']), ('T400', ['T400'])]:
        if nm[0] == 'L' : continue
        a = G1(ns)(rows); lo, hi = boot(rows, G1(ns), 400); b = B1(ns)(rows); c = mean([mean([float(mv(d, n) != d['A']) for n in ns]) for d in rows])
        print(f'  {nm:28s} gain {a:6.2f} [{lo:.2f}, {hi:.2f}]  plays B {b:.3f}  leaves A {c:.3f}')
    for nm, x, y, t in [('E of P100', ['P100'], R4, 'T100'), ('E of H100', ['H100'], H4, 'T100'), ('E of N100', ['N100'], N2, 'T100'), ('E of S100', ['S100'], R4, 'T100'), ('E of P200', ['P200'], ['R200.0'], 'T200'), ('E of P400', ['P400'], ['R400.0'], 'T400'), ('E of H200', ['H200'], ['HR200.0'], 'T200')]:
        show(nm + ', % of the root push', rows, lambda r, x=x, y=y, t=t: (G1(x)(r) - G1(y)(r)) / (G1([t])(r) or 1), 100)
    def need(n, s):
        o = []
        for d in rows:
            r = d.get(n, 'fail').split(':'); t = d.get('t' + n[1])
            o.append(s * (int(t) - int(r[3])) if t and len(r) > 3 and r[1] == '1' else None)
        return o
    a, b = need('ra', -1), need('rb', 1)
    for nm, v in [('A overrated at its leaf', a), ('B underrated at its leaf', b)]:
        w = sorted(x for x in v if x is not None)
        if w: print(f'  {nm}: median {w[len(w)//2]}, quartiles {w[len(w)//4]} {w[3*len(w)//4]}, >=25 {sum(x>=25 for x in w)/len(rows):.3f} of all, >=50 {sum(x>=50 for x in w)/len(rows):.3f}, <=-25 {sum(x<=-25 for x in w)/len(rows):.3f}')
    print('  either leaf wrong by 25+ as needed', mean([(x or 0) >= 25 or (y or 0) >= 25 for x, y in zip(a, b)]), ' sum of both >= 50:', mean([(x or 0) + (y or 0) >= 50 for x, y in zip(a, b)]))
    print('  either wrong by 25+ the OTHER way', mean([(x or 0) <= -25 or (y or 0) <= -25 for x, y in zip(a, b)]))
    if kind == 'rise':
        for n in ('LT', 'LP', 'LH', 'LR', 'LHR'): print(f'  {n}: B at 100k {mean([mv(d, n) == d["B"] for d in rows]):.3f}; gain {mean([gain(d, n) for d in rows]):.2f}; B at 100k where its short twin chose B', round(mean([mv(d, n) == d['B'] for d in rows if mv(d, dict(LT='T100', LP='P100', LH='H100', LR='R100.0', LHR='HR100.0')[n]) == d['B']]), 3))
        c = defaultdict(int); nn = 0; sh = []; plies = []
        for d in rows:
            if d.get('rb', 'fail') == 'fail' or d.get('db', 'fail') == 'fail': c['replay failed'] += 1; continue
            s, l = d['rb'].split(':'), d['db'].split(':'); a, b = s[4].split(','), l[4].split(','); j = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), None); t = d.get('tb')
            k = 'short line is the start of the long one' if j is None else 'new move of ours' if j % 2 == 0 else 'new reply of the opponent'; c[k] += 1
            if j: plies.append(j)
            a = d.get('ra', 'fail').split(':'); da = d.get('da', 'fail').split(':')
            if len(a) > 4 and len(da) > 4: sh.append((int(l[0]) - int(s[0]), int(a[0]) - int(da[0])))
        print('  long line of B against its short line:', {k: round(v / len(rows), 3) for k, v in c.items()}, 'first differing ply, median', sorted(plies)[len(plies) // 2])
        print('  B rises on deep replay by (mean)', round(mean([x for x, _ in sh]), 1), ', A falls by', round(mean([y for _, y in sh]), 1), '; B rises 25+', round(mean([x >= 25 for x, _ in sh]), 3))
        for n in ('I', 'IR'):
            x = [d[n].split(':') for d in rows if n in d]; print(f'  {n}: plays B within 8 rounds {mean([int(r[1]) for r in x]):.3f}; rounds', [sum(int(r[2]) == k and r[1] == '1' for r in x) for k in range(9)], 'boards moved where it worked', round(mean([int(r[3]) for r in x if r[1] == '1']), 1), 'gain', round(mean([gain(d, n) for d in rows if n in d]), 2))
rows = G['none']; e = [int(d['ta']) - int(d['ra'].split(':')[3]) for d in rows if 'ta' in d]
if e:
    w = sorted(abs(x) for x in e); print(f'\n== no switch: {len(rows)}; normal error at such a leaf: median size {w[len(w)//2]}, 75% {w[3*len(w)//4]}, mean {mean(e):.1f}, rms {mean([x*x for x in e])**.5:.0f}')
    for h in 'kh':
        x = [d for d in rows if h + 'plant' in d]; y = [d for d in x if mv(d, h + 'plant') != d['A']]
        print(f'  plant {h}: {len(y)} of {len(x)} go wrong; same leaf found again {mean([d.get(h+"found") == "1" for d in y]):.2f}; repaired:', {n: round(mean([mv(d, h + n) == d['A'] for d in y]), 2) for n in ('fix100', 'fix200', 'rnd100.0', 'rnd100.1', 'push100')}, 'cost of the plant', round(mean([gain(d, h + 'plant') for d in y]), 2))
    x = [d for d in rows if 'iboards' in d]; y = [d for d in x if d['iboards'] != '99']
    print(f'  thick plant: {len(y)} of {len(x)} go wrong, boards', sorted(int(d['iboards']) for d in y)[::max(1, len(y) // 10)], 'repaired within 8 rounds', {n: round(mean([int(d[n].split(':')[1]) for d in y if n in d]), 2) for n in ('iI', 'iR')})
# how much is there: all roots
n = tot = sw = ri = 0
for f in glob.glob(D + 'g?.txt'):
    for l in open(f):
        t = [x.split(':') for x in l.rstrip('\n').split('\t')[3].split(' ')]; s = [x for x in t if int(x[3]) <= 25000]; q = [x for x in t if int(x[3]) <= 100000]
        if not s or not q or abs(int(q[-1][1])) > 450: continue
        n += 1; w = s[-1][2] != q[-1][2]; sw += w; ri += w and int(q[-1][1]) - int(s[-1][1]) >= 50
if n:
    o = G['fall'] + G['flat']; g1, g2 = G1(['B'])(G['rise']), G1(['B'])(o) if o else 0
    print(f'\n== {n} eligible roots, switches {sw/n:.3f}, selected {ri/n:.4f}; gain of a switch: selected {g1:.2f}, others {g2:.2f}; selected hold {ri*g1/(ri*g1+(sw-ri)*g2):.3f} of the gain of all switches')
