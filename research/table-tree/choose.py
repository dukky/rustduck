"""choose.py REV-DATA: after the short nets (12 million, seed 1): every form's best rate by its mean gain on H3 and V over `base`; the lowest rate within 0.2 points of the best
(short runs flatter high rates). Prints the arms of the long runs in order: the better tree, its random control (at
the tree's rate), `flat32`, `lanes64`, the other tree and its control."""
import sys
t = {l.split('\t')[0]: [float(x) for x in l.split('\t')[5:7]] for l in open(f'runs/{sys.argv[1]}/results.tsv') if l.split('\t')[1:3] == ['1', '12']}
g = {a: sum(100 * (1 - x / b) for x, b in zip(v, t['base'])) / 2 for a, v in t.items()}
print({a: round(x, 2) for a, x in g.items()}, file=sys.stderr)
def best(k):
    n = [k, k + 'x3', k + 'x10']; m = max(g[a] for a in n); return next(a for a in n if g[a] > m - 0.2)
a, b = best('tiles16'), best('lines12')
if g[b] > g[a]: a, b = b, a
rand = lambda k: k.replace('tiles', 'rand').replace('lines', 'twins')
print(a, rand(a), best('flat32'), best('lanes64'), b, rand(b))
