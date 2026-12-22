"""netcmp.py DIR LAYOUT REF NET: paired loss difference NET - REF on held-out search and ordinary positions, by game.
Loss = squared error in expected score against the fresh 5k label. Each position has two perspectives (own king facing
the other side's pieces); the band rows count each of them with weight 1/2. Near an edge: losing the cheapest non-pawn
piece, or having one more minor, moves either perspective to another band of LAYOUT (l5 or q4)."""
import sys, math, random
from collections import defaultdict
D, LAY, REF, NET = sys.argv[1:]
sg = lambda x: 1 / (1 + math.exp(-max(-8000, min(8000, x)) / 400))
V = {'n': 3, 'b': 3, 'r': 5, 'q': 9}; NB = ['0-4', '5-6', '7-9', '10-15', '16+']
b5 = lambda m: (m >= 5) + (m >= 7) + (m >= 10) + (m >= 16)
bq = lambda m, q: 2 * (q > 0) + (m >= (28 if q else 8))
def near(P):  # P: piece letters of one side
    m = sum(V[c] for c in P); q = P.count('q'); band = (lambda m, q: b5(m)) if LAY == 'l5' else bq; here = band(m, q)
    lose = min(P, key=V.get) if P else None
    return (lose and band(m - V[lose], q - (lose == 'q')) != here) or band(m + 3, q) != here
def load(s, n):
    return [float(l.rsplit(' | ', 1)[1]) for l in open(f'{D}/{n}.{s}.ev')]
rng = random.Random(5)
for s in ('hs', 'ho'):
    R = [l.split(' | ') for l in open(f'{D}/{s}.tsv')]; a, b = load(s, REF), load(s, NET); assert len(R) == len(a) == len(b)
    y = [sg(int(r[1]) if ' w ' in r[0] else -int(r[1])) for r in R]
    k = {}  # best scale per net (all positions)
    for n, v in ((REF, a), (NET, b)): k[n] = min((sum((sg(v[i] * f / 100) - y[i]) ** 2 for i in range(0, len(y), 5)), f) for f in range(80, 121, 2))[1] / 100
    T = defaultdict(lambda: defaultdict(lambda: [0.0, 0.0, 0.0]))
    for i, r in enumerate(R):
        la, lb = (sg(a[i]) - y[i]) ** 2, (sg(b[i]) - y[i]) ** 2; g = int(r[4]); f = r[0].split()[0]
        W = [c.lower() for c in f if c in 'NBRQ']; B = [c for c in f if c in 'nbrq']
        def add(key, w, x=la, z=lb): c = T[key][g]; c[0] += w; c[1] += w * x; c[2] += w * z
        add('all', 1); add('all, best scale', 1, (sg(a[i] * k[REF]) - y[i]) ** 2, (sg(b[i] * k[NET]) - y[i]) ** 2)
        if abs(int(r[1])) < 600: add('|label|<600', 1)
        for P in (W, B): add('faced ' + NB[b5(sum(V[c] for c in P))], .5)
        add('near a band edge' if near(W) or near(B) else 'not near an edge', 1)
    G = sorted(T['all']); J = [rng.choices(G, k=len(G)) for _ in range(400)]
    print(f'== {"search" if s == "hs" else "ordinary"} positions, {len(R)}, {len(G)} games; {NET} - {REF}, x 1e-6; best scales {k}')
    for key in ['all', 'all, best scale', '|label|<600'] + ['faced ' + n for n in NB] + ['near a band edge', 'not near an edge']:
        t = T[key]
        def d(gs):
            n = x = z = 0
            for g in gs:
                if g in t: c = t[g]; n += c[0]; x += c[1]; z += c[2]
            return (z - x) / n * 1e6, 100 * (z / x - 1), n, x / n
        m = d(G); B = sorted(d(j)[0] for j in J); print(f'{key:18s} n {m[2]:8.0f} ref loss {m[3]:.6f} diff {m[0]:+7.1f} [{B[10]:+.1f}, {B[389]:+.1f}] ({m[1]:+.2f}%)')
