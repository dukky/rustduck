"""paired.py: arm against arm on the openings both played (intervals from the difference by opening), and the last effects against the all-new games on the same lines."""
import glob, re, math, collections, sys
R = collections.defaultdict(dict)
for f in glob.glob('games/*.pgn'):
    n, s = re.match(r'.*/(\w+)-(\d+)\.pgn', f).groups()
    for g in open(f).read().split('[Event ')[1:]:
        h = dict(re.findall(r'\[(\w+) "([^"]*)"\]', g))
        if h['Result'] == '*': continue
        x = {'1-0': 1., '0-1': 0.}.get(h['Result'], .5); R[n].setdefault(h['FEN'], []).append(x if h['White'] == n else 1 - x)
V = {n: {o: sum(p) / 2 for o, p in d.items() if len(p) == 2} for n, d in R.items()}
def cmp(a, b):
    k = [o for o in V[a] if o in V[b]]; d = [V[a][o] - V[b][o] for o in k]; m = sum(d) / len(d); s = (sum((x - m) ** 2 for x in d) / (len(d) - 1) / len(d)) ** .5; p = sum(V[a][o] + V[b][o] for o in k) / 2 / len(k); c = 400 / math.log(10) / (p * (1 - p))
    print(f'{a:9s} less {b:9s} {m * c:+6.1f} +-{1.96 * s * c:4.1f}  on {len(k)} shared openings')
for a, b in [('allnew', f'drop{i}') for i in range(6)] + [('allnew', 'pairnew'), ('pairnew', 'alone0'), ('pairnew', 'alone1'), ('drop0', 'alone1'), ('drop1', 'alone0'), ('alone0', 'alone1'), ('pairold', 'alone2')]: cmp(a, b)
