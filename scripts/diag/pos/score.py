"""score.py DIR ARM=net.ev,net.ev ...: search/ordinary error of each arm, share of the gap closed.
DIR/{hs,ho,v19}.tsv: `FEN | label(White) | result | static(White) | gid`; NET.ev = NET.{hs,ho,v19}.ev from
`nnue-trainer fen-eval` (side to move), same line order. Arm errors are means over the arm's nets (seeds).
Bootstrap: whole games, the same resample for every arm; ordinary errors reweighted to the search cells."""
import sys, math, random
from collections import defaultdict
D = sys.argv[1]; ARMS = {a.split('=')[0]: a.split('=')[1].split(',') for a in sys.argv[2:]}
sg = lambda x: 1 / (1 + math.exp(-max(-8000, min(8000, x)) / 400))
def rows(s):
    R = []
    for l in open(f'{D}/{s}.tsv'):
        f, y, r, st, g = l.rstrip('\n').split(' | '); y = int(y)
        R.append((f, y, float(st), int(g), min(sum(c.isalpha() for c in f.split()[0]) // 6, 5) * 8 + min(abs(y) // 100, 7)))
    return R
def errs(R, s, net):
    if net == 'static': return [(sg(r[2]) - sg(r[1])) ** 2 for r in R]
    E = []
    for r, l in zip(R, open(f'{D}/{net}.{s}.ev'), strict=True):
        f, v = l.rsplit(' | ', 1); assert f == r[0]
        E.append((sg(float(v) if ' w ' in f else -float(v)) - sg(r[1])) ** 2)
    return E
SETS = {s: rows(s) for s in ('hs', 'ho', 'v19')}
ERR = {(s, n): errs(SETS[s], s, n) for s in SETS for A in ARMS.values() for n in A}
def table(s, lim):  # game -> cell -> [n, sum per net]
    nets = [n for A in ARMS.values() for n in A]; T = defaultdict(dict)
    for i, r in enumerate(SETS[s]):
        if abs(r[1]) >= lim: continue
        c = T[r[3]].setdefault(r[4], [0] + [0.0] * len(nets)); c[0] += 1
        for k, n in enumerate(nets): c[k + 1] += ERR[s, n][i]
    return T, {n: k + 1 for k, n in enumerate(nets)}
def tot(T, games):
    C = {}
    for g in games:
        for c, v in T.get(g, {}).items():
            C[c] = [a + b for a, b in zip(C[c], v)] if c in C else v
    return C
def stats(Ts, To, ix, games):
    S, O = tot(Ts, games), tot(To, games); cells = [c for c in S if c in O]; n = sum(S[c][0] for c in cells); out = {}
    for a, A in ARMS.items():
        for name, N in [(a, A)] + ([(m, [m]) for m in A] if len(A) > 1 else []):
            out[name] = (sum(S[c][ix[m]] for c in cells for m in N) / n / len(N), sum(O[c][ix[m]] / O[c][0] * S[c][0] for c in cells for m in N) / n / len(N))
    return out
ci = lambda v: '[%.4g, %.4g]' % (sorted(v)[int(.025 * len(v))], sorted(v)[int(.975 * len(v))])
rng = random.Random(3)
for lim in (600, 10 ** 9):
    Ts, ix = table('hs', lim); To, _ = table('ho', lim); G = sorted(set(Ts) | set(To)); m = stats(Ts, To, ix, G)
    print(f'== |label| < {lim}: {len(G)} games, search n {sum(v[0] for t in Ts.values() for v in t.values())}, ordinary n {sum(v[0] for t in To.values() for v in t.values())}')
    B = [stats(Ts, To, ix, rng.choices(G, k=len(G))) for _ in range(400)]
    for k, (s, o) in m.items(): print(f'{k:10s} search {s:.6f} ordinary(matched) {o:.6f} ratio {s/o:.3f} {ci([b[k][0]/b[k][1] for b in B])}')
    for x, y in (('b', 'c'), ('c', 'a'), ('b', 'a')):
        if x in m and y in m:
            sh = lambda q: (q[y][0] - q[x][0]) / (q[y][0] - q[y][1]); ds = lambda q: 100 * (q[x][0] / q[y][0] - 1); do = lambda q: 100 * (q[x][1] / q[y][1] - 1)
            print(f'{x} vs {y}: share of gap closed {sh(m):.3f} {ci([sh(b) for b in B])}; search error {ds(m):+.2f}% {ci([ds(b) for b in B])}; ordinary {do(m):+.2f}% {ci([do(b) for b in B])}')
T, ix = table('v19', 10 ** 9); G = sorted(T)
P = {g: [sum(v[k] for v in T[g].values()) for k in range(len(ix) + 1)] for g in G}
def v19(games):
    s = [sum(z) for z in zip(*(P[g] for g in games))]; return {a: sum(s[ix[n]] for n in A) / len(A) / s[0] for a, A in ARMS.items()} | {n: s[k] / s[0] for n, k in ix.items()}
m = v19(G); B = [v19(rng.choices(G, k=len(G))) for _ in range(400)]
print(f'== val-g19: {len(G)} games'); print(' '.join(f'{k} {v:.6f}' for k, v in m.items()))
for x, y in (('b', 'c'), ('c', 'a'), ('b', 'a')):
    if x in m and y in m: print(f'{x} vs {y}: {100*(m[x]/m[y]-1):+.2f}% {ci([100*(b[x]/b[y]-1) for b in B])}')
