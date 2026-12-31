"""read.py [DIR]: arms' Elo (95% by opening), and differences between arms on the openings both played."""
import glob, re, math, collections, sys
R = collections.defaultdict(dict)
for f in glob.glob((sys.argv[1] if len(sys.argv) > 1 else 'g') + '/*.pgn'):
    n, s = re.match(r'.*/(\w+)-(\d+)\.pgn', f).groups()
    for g in open(f).read().split('[Event ')[1:]:
        h = dict(re.findall(r'\[(\w+) "([^"]*)"\]', g))
        if h['Result'] != '*': x = {'1-0': 1., '0-1': 0.}.get(h['Result'], .5); R[n].setdefault((s, h['FEN']), []).append(x if h['White'] == n else 1 - x)
V = {n: {o: sum(p) / 2 for o, p in d.items() if len(p) == 2} for n, d in R.items()}; elo = lambda p: -400 * math.log10(1 / min(max(p, .001), .999) - 1)
def st(v): m = sum(v) / len(v); return m, 1.96 * (sum((x - m) ** 2 for x in v) / (len(v) - 1) / len(v)) ** .5
sl = lambda p: 0 if p in (0, 1) else 400 / math.log(10) / (p * (1 - p))
for n in V: m, c = st(list(V[n].values())); print(f'{n:8s} {elo(m):+6.1f} +-{c * sl(m):4.1f}  {2 * len(V[n])} games')
for a, b in (('q', 'r'), ('near', 'far'), ('quiet', 'tact'), ('missed', 'false'), ('score', 'missed'), ('score', 'false'), ('score', 'under'), ('full', 'q'), ('full', 'r')):
    if a in V and b in V: k = [o for o in V[a] if o in V[b]]; m, c = st([V[a][o] - V[b][o] for o in k]); p = sum(V[a][o] + V[b][o] for o in k) / 2 / len(k); print(f'{a} less {b}: {m * sl(p):+6.1f} +-{c * sl(p):4.1f} on {len(k)} openings')
