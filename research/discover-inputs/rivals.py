"""rivals.py: attacks among the best of equal frequency (fresh-pst); fall of each family's price when a net is given through-blocker rows (fresh-rel -> fresh-xray)."""
from groups import *
from collections import defaultdict
G, _ = groups('sieve/fresh-pst.bin'); o = sorted((g for g in G if G[g][1] >= 2500), key=lambda g: G[g][1]); k = len(o) // 20; top = []
for i in range(20):
    b = o[i * k:(i + 1) * k]; top += sorted(b, key=lambda g: -G[g][0])[:max(1, round(.02 * len(b)))]
for l in ('attack', 'pawn pair', 'through one', 'other'):
    print(f'{l:12} share of groups {sum(label(g) == l for g in o)/len(o):.3f}, of the best 2% in each of 20 classes of equal frequency {sum(label(g) == l for g in top)/len(top):.3f} ({len(top)} groups)')
S = {n: defaultdict(float) for n in ('fresh-rel', 'fresh-xray')}
for n in S:
    for g, v in groups(f'sieve/{n}.bin')[0].items(): S[n][label(g)] += v[0]
for l in S['fresh-rel']: a, b = S['fresh-rel'][l], S['fresh-xray'][l]; print(f'{l:12} {a:.3e} -> {b:.3e} ({100*(b/a-1):+.0f}%)')
