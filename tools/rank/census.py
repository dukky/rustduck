"""Where does the search ask the net, and what does the training data hold? census.py DIR (search.txt, own.txt, t80.txt from `aid::census`, `censusf`)"""
import sys, collections
d = sys.argv[1]
S = [list(map(int, l.split()[1:])) for l in open(d + '/search.txt')]           # depth pieces static dist tac noisy score
T = {k: [l.split()[1:] for l in open(f'{d}/{k}.txt')] for k in ('own', 't80')}
pct = lambda a: f'{100 * sum(a) / max(1, len(a)):5.1f}%'
err = lambda a: f'{sorted(a)[len(a) // 2] if a else 0:4d}'
def row(name, r): print(f'{name:34s} {len(r):6d}  tactical {pct([x[4] for x in r])}  best move noisy {pct([x[5] for x in r])}  median |search - static| tactical {err([abs(x[6] - x[2]) for x in r if x[4]])} quiet {err([abs(x[6] - x[2]) for x in r if not x[4]])}  noisy {err([abs(x[6] - x[2]) for x in r if x[5]])}')
row('search, all', S)
for n, f in (('quiescence', lambda x: x[0] <= 0), ('depth 1', lambda x: x[0] == 1), ('depth 2', lambda x: x[0] == 2), ('depth 3 to 5', lambda x: 3 <= x[0] <= 5), ('depth 6 up', lambda x: x[0] > 5)): row('  ' + n, [x for x in S if f(x)])
for a, b in ((0, 7), (8, 15), (16, 23), (24, 32)): row(f'  {a} to {b} pieces', [x for x in S if a <= x[1] <= b])
for a, b in ((-9999999, -300), (-300, -100), (-100, 0), (0, 100), (100, 300), (300, 9999999)): row(f'  static - bound {a} to {b}', [x for x in S if a <= x[3] < b])
for a, b in ((0, 50), (50, 200), (200, 500), (500, 99999)): row(f'  |static| {a} to {b}', [x for x in S if a <= abs(x[2]) < b])
for k in T:
    r = [[0, int(x[0]), int(x[1]), 0, int(x[2]), int(x[3]), int(x[4])] for x in T[k] if x[0] != 'check']
    print(); row(f'training {k} (in check {len(T[k]) - len(r)})', r)
    for a, b in ((0, 7), (8, 15), (16, 23), (24, 32)): row(f'  {a} to {b} pieces', [x for x in r if a <= x[1] <= b])
