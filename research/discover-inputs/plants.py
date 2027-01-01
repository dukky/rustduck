"""plants.py draw SIEVE.bin: twelve steps by the rule of section 6 -> plants.txt.   plants.py judge: their ranks among the steps of their two men, without and with the plants."""
import random, sys
from groups import *
def steps(): return [tuple(map(float, p.split(','))) for p in open('plants.txt').read().strip().split(';')]
if sys.argv[1] == 'draw':
    G, _ = groups(sys.argv[2])
    c = sorted(g for g, v in G.items() if g[0][0] == 0 and g[1][0] == 1 and g[4] == 0 and v[1] >= 50000 and label(g) == 'other')
    r = random.Random(20270101); men = {}; r.shuffle(c)
    for g in c: men.setdefault((g[0][1], g[1][1]), g)   # one step for each two men
    pick = list(men.values())[:12]
    open('plants.txt', 'w').write(';'.join(f"{g[0][1]},{g[1][1]},{g[2]},{g[3]},{r.choice((-0.1, 0.1))}" for g in pick) + '\n'); print(open('plants.txt').read())
else:
    for net in ('pst', 'pairs'):
        hit = []
        for run in ('fresh-', 'plants-'):
            G, _ = groups(f'sieve/{run}{net}.bin'); ranks = []
            for a, b, df, dr, _s in steps():
                g = ((0, int(a)), (1, int(b)), int(df), int(dr), 0)
                o = sorted((h for h in G if h[:2] == g[:2] and G[h][1] >= 1000), key=lambda h: -G[h][0]); ranks.append((o.index(g) + 1 if g in o else 999, len(o)))
            hit.append(sum(x <= 3 for x, _ in ranks)); print(net, run, ' '.join(f'{x}/{n}' for x, n in ranks))
        print(f'{net}: first three without plants {hit[0]} (bar at most 2), with plants {hit[1]} of 12 (bar 9)')
