"""ceiling.py DATA GAMES RESID: how much of the net's error could ANY function of pawns, kings and the side to move remove, if added to
its value? Two positions with the same pawns and kings share exactly that part, so the mean product of their errors is its variance; but
positions of one game share more than that. So: products of pairs with the same and with different pawns and kings, by how close they are.
RESID: `screen fit dump=base` (development games, held-out calibration). Intervals: bootstrap by opening group."""
import sys, random, collections
G = {w[0]: w for w in (l.strip().split(";") for l in open(sys.argv[2]))}
rows = [l.rstrip().split(";") for l in open(sys.argv[1])]
rows = [w for w in rows if G[w[0]][2] == "0"]
e = [float(x) for x in open(sys.argv[3])]
assert len(rows) == len(e), (len(rows), len(e))
def pk(f):
    f = f.split()
    return "".join(c if c in "pPkK/" else "." * (int(c) if c.isdigit() else 1) for c in f[0]) + f[1]
v = sum(x * x for x in e) / len(e)
by = collections.defaultdict(list)
for i, w in enumerate(rows): by[w[0]].append((i, pk(w[5]), w[5].split()[1]))
S = collections.defaultdict(lambda: collections.defaultdict(lambda: [0., 0]))
for g, l in by.items():
    for a in range(len(l)):
        for b in range(a):
            i, j = l[a], l[b]
            if i[2] != j[2]: continue
            t = S["one game, same" if i[1] == j[1] else "one game, different"][G[g][1]]
            t[0] += e[i[0]] * e[j[0]]; t[1] += 1
over = collections.defaultdict(lambda: collections.defaultdict(list))
for i, w in enumerate(rows): over[pk(w[5])][G[w[0]][1]].append(e[i])
for k, d in over.items():
    if len(d) < 2: continue
    for g, x in d.items():
        for h, z in d.items():
            if g < h: t = S["other openings, same"][g]; t[0] += sum(x) * sum(z); t[1] += len(x) * len(z)
print(f"{len(rows)} positions, error {v:.6f}")
R = random.Random(1)
for n, d in S.items():
    c = list(d.values()); f = lambda c: 100 * sum(x[0] for x in c) / max(1, sum(x[1] for x in c)) / v
    b = sorted(f(R.choices(c, k=len(c))) for _ in range(400))
    print(f"{n}: {f(c):.2f}% [{b[10]:.2f}, {b[389]:.2f}] of the error, {sum(x[1] for x in c)} pairs")
