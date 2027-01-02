"""groups.py: pairs of men by group: kinds (same side or opposite sides; twins fall into one group) x what the pair is on an empty board: attack (one could hit the other), line (on one line, no such attack),
near (neither, at most 2 files and ranks apart), far.   groups.py labels OUT   |   groups.py table TURNOVER NAME:AP-GROUPS-OUTPUT... [-- LIST]"""
import array, struct, sys
M = 768; K = 'PNBRQK'; pair = [(a, b) for a in range(M) for b in range(a + 1, M)]; W = ('attack', 'line', 'near', 'far')
def reach(m, s):
    k, c = m % 384 // 64, m // 384; x, y = s % 8 - m % 8, s % 64 // 8 - m % 64 // 8; X, Y = abs(x), abs(y)
    return [X == 1 and y == (1 if c == 0 else -1), X * Y == 2, X == Y, X * Y == 0, X == Y or X * Y == 0, max(X, Y) == 1][k]
def what(a, b):
    x, y = abs(a % 8 - b % 8), abs(a % 64 // 8 - b % 64 // 8)
    return 0 if reach(a, b) or reach(b, a) else 1 if x == y or x * y == 0 else 2 if max(x, y) <= 2 else 3
kinds = [(o, i, j) for o in (0, 1) for i in range(6) for j in range(i, 6) if (i, j) != (0, 0) and not (o == 0 and i == j == 5)]; num = {k: 4 * n for n, k in enumerate(kinds)}
def group(a, b): i, j = sorted((a % 384 // 64, b % 384 // 64)); return num.get((int(a // 384 != b // 384), i, j), -1)
g = [n + what(a, b) if n >= 0 else 65535 for a, b in pair for n in [group(a, b)]]
name = lambda x: ('own+own ' if kinds[x // 4][0] == 0 else 'own-their ') + K[kinds[x // 4][1]] + K[kinds[x // 4][2]] + ' ' + W[x % 4]
if sys.argv[1] == 'labels': open(sys.argv[2], 'wb').write(array.array('H', [x for x in g for _ in range(3)]).tobytes()); print(4 * len(kinds), 'groups'); sys.exit()
t = open(sys.argv[2], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:]); G = 4 * len(kinds); c, n = [0.0] * G, [0] * G
for q, x in enumerate(g):
    if x != 65535: c[x] += t[2 * q] / ev; n[x] += t[2 * q + 1] > 0
if '--' in sys.argv:
    i = sys.argv.index('--'); kept = [0.0] * G
    for x in array.array('I', open(sys.argv[i + 1], 'rb').read()):
        if g[x // 3] != 65535: kept[g[x // 3]] += t[2 * (x // 3)] / ev
    rest = sys.argv[3:i]
else: kept, rest = None, sys.argv[3:]
for r in rest:
    nm, f = r.split(':'); L = open(f).read().splitlines(); base = {l.split()[0]: float(l.split()[1]) for l in L if l.split()[0] in ('all', 'none') and len(l.split()) == 2}; v = {int(l.split('\t')[0]): [float(x) for x in l.split('\t')[1:]] for l in L if '\t' in l}
    tot = base['none'] - base['all']; print(f"\n{nm}: loss {base['all']:.6f}, without any pairs {base['none']:.6f}. Percent of the loss; 'left out' = loss gained by switching the group off, 'alone' = by it alone; per change = left out / changes an evaluation")
    u = 100 / base['all']
    print(' by what they are (single groups added up):'); [print(f'  {W[k]:7} {sum(c[x] for x in v if x % 4 == k):6.2f} ch  {u * sum(v[x][0] for x in v if x % 4 == k):+.3f}  per change {u * sum(v[x][0] for x in v if x % 4 == k) / sum(c[x] for x in v if x % 4 == k):+.4f}') for k in range(4)]
    for _ in (0,):
        o = sorted(v, key=lambda x: -v[x][0])
        print(' by loss:'); [print(f'  {name(x):24} {n[x]:6} rows {c[x]:6.2f} ch  left out {u * v[x][0]:+.3f} +-{1.96 * u * v[x][1]:.3f}  alone {u * v[x][2]:+.3f}  per change {u * v[x][0] / max(c[x], 1e-9):+.3f}' + (f'  kept {kept[x] / max(c[x], 1e-9):.0%}' if kept else '')) for x in o[:14]]
        o = sorted((x for x in v if v[x][0] > 1.96 * v[x][1]), key=lambda x: -v[x][0] / max(c[x], 1e-9))
        print(' by change (only where the loss is surely above zero):'); [print(f'  {name(x):24} {n[x]:6} rows {c[x]:6.2f} ch  left out {u * v[x][0]:+.3f} +-{1.96 * u * v[x][1]:.3f}  per change {u * v[x][0] / max(c[x], 1e-9):+.3f}') for x in o[:12]]
        print(f'  sum of all groups left out one by one {u * sum(x[0] for x in v.values()):+.2f}, all pairs together {u * tot:+.2f}')
