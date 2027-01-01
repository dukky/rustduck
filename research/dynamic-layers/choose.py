"""choose.py REV-DATA: after the short nets (12 million, seed 1): each form's best rate by its mean gain on H3 and V over `base`; x3 if it is within 0.3 points of the best
(short runs flatter high rates). Prints the arms of the long runs: d2 q2 n2 d1 d0. d2 and q2 each with the clip at Z = 4; d2 with the near clip if that is 0.3 points better at x3."""
import sys
t = {l.split('\t')[0]: [float(x) for x in l.split('\t')[5:7]] for l in open(f'runs/{sys.argv[1]}/results.tsv') if l.split('\t')[1:3] == ['1', '12']}
g = {a: sum(100 * (1 - x / b) for x, b in zip(v, t['base'])) / 2 for a, v in t.items()}
print({a: round(x, 2) for a, x in g.items()}, file=sys.stderr)
def best(k, z):
    n = [f'{k}x{r}{z}' for r in (1, 3, 10)]; b = max(n, key=lambda a: g[a]); return n[1] if g[n[1]] > g[b] - 0.3 else b
d = best('d2', 'z4')
if g['d2x3'] > g['d2x3z4'] + 0.3: d = 'd2x3'
print(d, best('q2', 'z4'), best('n2', ''), 'd1' + d[2:], 'd0')
