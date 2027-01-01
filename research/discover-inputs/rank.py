"""rank.py DIR: kinds of man-and-empty-square facts on the small and the wide net with relations and pawn pairs: price, its noise (as if halves were independent noise), rate; and how far the two nets agree."""
import sys
from groups import *
from kinds import ctrl, reach, CTRL, ST
K128 = 128; d = sys.argv[1]
KINDS = {'square in front of a pawn': lambda g: g[1] == 0 and g[2] == 0 and g[3] == (1 if g[0] == 0 else -1),
         'squares a pawn hits': lambda g: g[1] == 0 and reach(g), 'squares next to a king': lambda g: g[1] == 5 and reach(g),
         'squares a knight hits': lambda g: g[1] == 1 and reach(g), 'squares on a bishop, rook or queen line': lambda g: g[1] in (2, 3, 4) and reach(g),
         'pawn and far square (3 or more)': lambda g: g[1] == 0 and max(g[2], abs(g[3])) >= 3, 'all others': lambda g: True}
def kind(g): return next(k for k, f in KINDS.items() if f(g))
def table(p):
    T = defaultdict(lambda: [0.0, 0.0, 0.0])
    for i, n, e, a, b, ab, cases, _ in read(p):
        m, r = divmod(i - CTRL, 256); s, st = divmod(r, 4); g = (m // 384, m // 64 % 6, abs(s % 8 - m % 8), s // 8 - m % 64 // 8, st)
        for k in (kind(g), 'sum'): v = T[k]; w = 2 / e / cases; v[0] += w * ab; v[1] += w * w * a * b / K128; v[2] += n / cases
    return T
A, B = table(d + '/pairs-ctrl.bin'), table(d + '/widepairs-ctrl.bin')
print(f'{"kind":42}{"active a side":>14}{"small: price":>14}{"noise":>10}{"wide: price":>14}{"noise":>10}{"wide, for each active":>24}')
for k in sorted(B, key=lambda k: -B[k][0] / B[k][2]): print(f'{k:42}{B[k][2]:14.2f}{A[k][0]:14.2e}{A[k][1]**.5:10.1e}{B[k][0]:14.2e}{B[k][1]**.5:10.1e}{B[k][0]/B[k][2]:24.2e}')
def spear(x, y):
    def r(v):
        o = sorted(range(len(v)), key=lambda i: v[i]); q = [0] * len(v)
        for j, i in enumerate(o): q[i] = j
        return q
    x, y = r(x), r(y); n = len(x); m = (n - 1) / 2; return sum((a - m) * (b - m) for a, b in zip(x, y)) / (n * (n * n - 1) / 12)
def agree(a, b, what, rate):
    c = [g for g in a if g in b and a[g][1] >= rate and b[g][1] >= rate]; x, y = [a[g][0] for g in c], [b[g][0] for g in c]
    ta, tb = (set(sorted(c, key=lambda g: -s[g][0])[:100]) for s in (a, b)); f = [a[g][1] for g in c]
    print(f'{what}: {len(c)} groups, rank correlation small and wide {spear(x, y):.2f}; frequency and wide {spear(f, y):.2f}; {len(ta & tb)} of the best 100 in common (chance {1e4/len(c):.1f})')
agree(ctrl(d + '/pairs-ctrl.bin'), ctrl(d + '/widepairs-ctrl.bin'), 'man and empty square', .0005)
p, q = groups(d + '/pairs.bin')[0], groups(d + '/widepairs.bin')[0]; agree(p, q, 'pairs of men', 5000)
for n in ('rel', 'pairs', 'wide', 'widepairs'):
    T = defaultdict(lambda: [0.0, 0.0, 0.0])
    for i, nn, e, a, b, ab, cases, _ in read(f'{d}/{"fresh-rel" if n == "rel" else n}.bin'):
        x, y = unpair(i // 3); g = ((x // 384, x // 64 % 6), (y // 384, y // 64 % 6), abs(y % 8 - x % 8), (y % 64) // 8 - (x % 64) // 8, i % 3); v = T[label(g)]; w = 2 / e / cases; v[0] += w * ab; v[1] += w * w * a * b / K128; v[2] += nn / cases
    print(n, {k: f'{v[0]:.2e} +- {v[1]**.5:.0e}, {v[2]:.1f} active' for k, v in T.items()})
