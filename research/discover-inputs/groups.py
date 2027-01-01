"""groups.py SIEVE.bin [TOP] [--less OTHER.bin]: pools the sieve's pair facts into groups (two men, step, class), ranks them, and judges them by labels that the method never sees."""
import struct, sys, math
from collections import defaultdict
MEN = 768; K = 'PNBRQK'
start = [0]
for a in range(MEN): start.append(start[-1] + MEN - 1 - a)
import bisect
def unpair(i):
    a = bisect.bisect_right(start, i) - 1
    return a, a + 1 + i - start[a]
def read(path):
    b = open(path, 'rb').read()
    for r in struct.iter_unpack('<I7f', b): yield r
def hits(c, k, df, dr):
    """A man of side c and kind k reaches the step (df, dr) on an empty board."""
    a, b = abs(df), abs(dr)
    if k == 0: return a == 1 and dr == (1 if c == 0 else -1)
    if k == 1: return a * b == 2
    if k == 5: return max(a, b) == 1
    return k in (2, 4) and a == b or k in (3, 4) and (a == 0) != (b == 0)
def label(g):
    (ca, ka), (cb, kb), df, dr, cl = g
    h = hits(ca, ka, df, dr) or hits(cb, kb, -df, -dr)
    if h and cl == 0: return 'attack'
    if ka == 0 and kb == 0 and df <= 1: return 'pawn pair'
    slide = (ka in (2, 3, 4) and hits(ca, ka, df, dr)) or (kb in (2, 3, 4) and hits(cb, kb, -df, -dr))
    if slide and cl == 1: return 'through one'
    return 'other'
def name(g):
    (ca, ka), (cb, kb), df, dr, cl = g
    return f"{'own' if ca == 0 else 'their'} {K[ka]} - {'own' if cb == 0 else 'their'} {K[kb]} step {df},{dr:+d} {['open', 'one between', 'more'][cl]}"
def groups(path):
    G = defaultdict(lambda: [0.0, 0.0, 0, 0.0]); tot = 0
    for i, n, e, a, b, ab, cases, _ in read(path):
        if i >= 3 * start[-1]: continue
        x, y = unpair(i // 3)
        g = ((x // 384, x // 64 % 6), (y // 384, y // 64 % 6), abs(y % 8 - x % 8), (y % 64) // 8 - (x % 64) // 8, i % 3)
        v = G[g]; gain = 2 * ab / e / cases; v[0] += gain; v[1] += n; v[2] += 1; v[3] += 2 * ab / n / cases; tot += gain
    return G, tot
def auc(p, q):
    s = sorted([(x, 1) for x in p] + [(x, 0) for x in q]); r = 0; c = 0
    for x, l in s:
        if l: r += c
        else: c += 1
    return r / (len(p) * len(q))
if __name__ == '__main__':
    G, tot = groups(sys.argv[1]); top = int(sys.argv[2]) if len(sys.argv) > 2 else 25
    big = {g: v for g, v in G.items() if v[1] >= 5000}
    o = sorted(big, key=lambda g: -big[g][0]); labs = ('attack', 'pawn pair', 'through one', 'other')
    print(f'sum of gains {tot:.3e}; groups {len(G)}, with 5,000 cases {len(big)}')
    for l in labs:
        n = sum(label(g) == l for g in o); t = sum(label(g) == l for g in o[:100])
        gs = sum(big[g][0] for g in o if label(g) == l); cs = sum(big[g][1] for g in o if label(g) == l)
        print(f'{l:12} share of groups {n/len(o):.3f}, of the best 100 {t/100:.2f} ({t/100/max(n/len(o),1e-9):.1f}x); gain {gs:.3e}, a million cases {gs/max(cs,1)*1e6:.3e}')
    by = defaultdict(lambda: ([], []))
    for g in big:
        for (c, k), (df, dr) in ((g[0], (g[2], g[3])), (g[1], (-g[2], -g[3]))):
            if label(g) != 'attack' or hits(c, k, df, dr): by[(k, g[0], g[1])][0 if label(g) == 'attack' else 1].append(big[g][0] / big[g][1])
    per = defaultdict(list)
    for (k, *_), (p, q) in by.items():
        if len(p) >= 1 and len(q) >= 3: per[k].append(auc(p, q))
    m = {K[k]: sum(v) / len(v) for k, v in sorted(per.items())}
    print('AUC attack against other steps of the same two men, by attacker:', {k: round(v, 3) for k, v in m.items()}, 'mean', round(sum(m.values()) / len(m), 3))
    for g in o[:top]: print(f'  {big[g][0]:.3e}  {int(big[g][1]):>9} cases  {name(g)}  [{label(g)}]')
