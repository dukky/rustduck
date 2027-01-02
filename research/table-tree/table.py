"""table.py REV-DATA BASE ARM...: for runs/REV-DATA (FROM=REV-DATA,REV-DATA: nets that are not there are read from these folders): gain of each arm over BASE in percent of its loss on H3, V, and H beside them, with 95% by bootstrap over
groups of 8,192 neighbouring positions, paired between arms; then the differences between the arms named, the first against each other one. SEED, M: seed 1, 100 millions."""
import array, os, random, sys
d, base, arms = 'runs/' + sys.argv[1], sys.argv[2], sys.argv[3:]; s, m = os.environ.get('SEED', '1'), os.environ.get('M', '100')
def load(a, k):
    p = f"blocks/{a.replace(':', '-')}-s{s}-{m}.{k}"; p = next(q for q in [f'{d}/{p}'] + [f'runs/{x}/{p}' for x in os.environ.get('FROM', '').split(',')] if os.path.exists(q))
    v = array.array('d', open(p, 'rb').read()); return [sum(v[i:i + 16]) for i in range(0, len(v), 16)]
def ci(z): z = sorted(z); return f'[{z[25]:+.2f}, {z[974]:+.2f}]'
for k in ('H8' if base.endswith('+s8') else 'H3', 'V', 'H'):
    L = {a: load(a, k) for a in [base] + arms}; n = len(L[base]); r = random.Random(1); D = [[r.randrange(n) for _ in range(n)] for _ in range(1000)]
    B = {a: [sum(x[j] for j in i) for i in D] for a, x in L.items()}; g = {a: 100 * (1 - sum(L[a]) / sum(L[base])) for a in arms}
    G = {a: [100 * (1 - y / x) for x, y in zip(B[base], B[a])] for a in arms}
    for a in arms:
        print(f'{k:2} {a:8} {g[a]:+.2f}% {ci(G[a])}' + (f'   {arms[0]} over it {g[arms[0]] - g[a]:+.2f} {ci([x - y for x, y in zip(G[arms[0]], G[a])])}' if a != arms[0] else ''))
