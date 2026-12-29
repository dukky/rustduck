"""games.py DIR: arms' Elo with 95% intervals by opening pair, from the pgns; interaction of uses."""
import sys, glob, re, math, collections
R = collections.defaultdict(dict)
for f in glob.glob(sys.argv[1] + '/*.pgn'):
    n, s = re.match(r'.*/(\w+)-(\d+)\.pgn', f).groups()
    for g in open(f).read().split('[Event ')[1:]:
        h = dict(re.findall(r'\[(\w+) "([^"]*)"\]', g))
        if h['Result'] == '*': continue
        x = {'1-0': 1., '0-1': 0.}.get(h['Result'], .5); x = x if h['White'] == n else 1 - x
        R[n].setdefault((int(s) + int(h['Round']) - 1 if False else (s, h['FEN'])), []).append(x)
elo = lambda p: -400 * math.log10(1 / p - 1)
out = {}
for n in sorted(R):
    v = [sum(p) / 2 for p in R[n].values() if len(p) == 2]
    if len(v) < 20: continue
    m = sum(v) / len(v); se = (sum((x - m) ** 2 for x in v) / (len(v) - 1) / len(v)) ** .5; k = 400 / math.log(10) / (m * (1 - m))
    out[n] = (elo(m), 1.96 * se * k); print(f'{n:10s} {elo(m):+6.1f} +-{1.96 * se * k:4.1f}  {2 * len(v)} games')
if 'allnew' in out:
    A = out['allnew']; print('use  alone          last           interaction    share')
    for i, u in enumerate(('QS', 'RFP', 'NULL', 'FUT', 'RED', 'PROB')):
        if f'alone{i}' not in out or f'drop{i}' not in out: continue
        a, d = out[f'alone{i}'], out[f'drop{i}']; l = (A[0] - d[0], math.hypot(A[1], d[1]))
        print(f'{u:4s} {a[0]:+6.1f} +-{a[1]:4.1f}   {l[0]:+6.1f} +-{l[1]:4.1f}   {l[0] - a[0]:+6.1f} +-{math.hypot(l[1], a[1]):4.1f}   {(a[0] + l[0]) / 2:+6.1f} +-{math.hypot(l[1], a[1]) / 2:4.1f}')
