"""ceiling.py DATA GAMES RESID: how much of the net's error could ANY function of pawns, kings and the side to move remove, if added to
its value? Positions with the same pawns and kings share exactly that part, so the mean product of their errors contains its variance; but
positions of one game share more. So pairs are sorted by how many squares differ in the OTHER pieces: the more differ, the less else is
shared. `same` at a distance is an upper bound; `same - different` at equal distance a lower guess, since different pawns still share a lot.
Pairs from one search and pairs with equal boards are left out. RESID: `screen fit dump=base`. Intervals: bootstrap by opening group."""
import sys, random, collections
G = {w[0]: w for w in (l.strip().split(";") for l in open(sys.argv[2]))}
rows = [w for w in (l.rstrip().split(";") for l in open(sys.argv[1])) if G[w[0]][2] == "0"]
e = [float(x) for x in open(sys.argv[3])]
assert len(rows) == len(e), (len(rows), len(e))
v = sum(x * x for x in e) / len(e)
def cut(f):
    f = f.split()
    b = "".join("." * int(c) if c.isdigit() else c for c in f[0] if c != "/")
    return "".join(c if c in "pPkK" else "." for c in b) + f[1], [0 if c in "pPkK." else ord(c) for c in b], f[1]
P = [cut(w[5]) for w in rows]
near = lambda d: "1-2" if d <= 2 else "3-4" if d <= 4 else "5-6" if d <= 6 else "7-9" if d <= 9 else "10+"
S = collections.defaultdict(lambda: collections.defaultdict(lambda: [0., 0]))
by = collections.defaultdict(list)
for i, w in enumerate(rows): by[w[0]].append(i)
for g, l in ({} if 'cross' in sys.argv else by).items():
    for a in range(len(l)):
        for b in range(a):
            i, j = l[a], l[b]
            if rows[i][-1] == rows[j][-1] or P[i][2] != P[j][2]: continue
            d = sum(x != y for x, y in zip(P[i][1], P[j][1]))
            if d == 0: continue
            t = S[("same" if P[i][0] == P[j][0] else "different", near(d))][G[g][1]]
            t[0] += e[i] * e[j]; t[1] += 1
over = collections.defaultdict(list)
for i, w in enumerate(rows): over[P[i][0]].append(i)
X = collections.defaultdict(lambda: [0., 0])
for l in over.values():
    for a in range(len(l)):
        for b in range(a):
            i, j = l[a], l[b]
            g, h = G[rows[i][0]][1], G[rows[j][0]][1]
            if g != h and P[i][1] != P[j][1]:
                t = X[(g, h)]; t[0] += e[i] * e[j]; t[1] += 1
print(f"{len(rows)} positions, {len(set(G[w[0]][1] for w in rows))} opening groups, error {v:.6f}")
groups = sorted(set(G[w[0]][1] for w in rows)); R = random.Random(1)
draws = [collections.Counter(R.choices(groups, k=len(groups))) for _ in range(400)]
def f(d, c=None):
    s = n = 0
    for g, x in d.items():
        k = 1 if c is None else c[g]
        s += k * x[0]; n += k * x[1]
    return 100 * s / n / v if n else 0.
def ci(x): x = sorted(x); return f"[{x[10]:.2f}, {x[389]:.2f}]"
# Pairs across openings belong to two groups: each draw weighs them by both.
def cross(c=None):
    s = n = 0
    for (g, h), x in X.items():
        k = 1 if c is None else c[g] * c[h]
        s += k * x[0]; n += k * x[1]
    return 100 * s / n / v if n else 0.
print(f"DECIDES same pawns and kings, other openings: {cross():.2f}% {ci([cross(c) for c in draws])} ({sum(x[1] for x in X.values())} pairs, {len(X)} pairs of groups)")
if "cross" in sys.argv: sys.exit()
for d in ("1-2", "3-4", "5-6", "7-9", "10+"):
    a, b = S.get(("same", d)), S.get(("different", d))
    if not a: continue
    o = f"{d} squares: same {f(a):.2f}% {ci([f(a, c) for c in draws])} ({sum(x[1] for x in a.values())} pairs)"
    if b: o += f", different {f(b):.2f}% {ci([f(b, c) for c in draws])}, difference {f(a) - f(b):.2f} {ci([f(a, c) - f(b, c) for c in draws])}"
    print(o)
