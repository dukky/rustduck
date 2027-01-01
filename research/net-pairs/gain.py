"""gain.py WIDTH MILLIONS SEED BASE ARM...: gain of each arm over BASE in percent of its loss, H and V, with 95% by bootstrap over blocks of 512 neighbouring
positions in groups of 16 (games are shorter than that); run where the blocks are."""
import array, random, sys
w, m, s, base, arms = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:]
def load(a, k):
    v = array.array('d', open(f"blocks/{a.replace('/', '_').replace(':', '-')}-s{s}-h{w}-{m}.{k}", 'rb').read()); return [sum(v[i:i + 16]) for i in range(0, len(v), 16)]
for a in arms:
    o = []
    for k in 'HV':
        x, y = load(base, k), load(a, k); n = len(x); r = random.Random(1); z = []
        for _ in range(1000):
            i = [r.randrange(n) for _ in range(n)]; p = sum(x[j] for j in i); z.append(100 * (p - sum(y[j] for j in i)) / p)
        z.sort(); o.append(f"{k} {100 * (sum(x) - sum(y)) / sum(x):+.2f}% [{z[25]:+.2f}, {z[974]:+.2f}]")
    print(a, '  '.join(o))
