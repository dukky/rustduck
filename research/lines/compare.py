"""compare.py BASE ARM... (names as in err/, without .H3; base and arms as NAME or, for two seeds, with {} in place of the seed's number): less error than BASE
in %, 95% by resampling blocks of 8,192 neighbouring positions; then on H by how common the rarest pattern of a position is (data/H3.rank from `lines-rank`);
then the gap: gain in training loss less gain on H."""
import array, os, random, sys
base, arms = sys.argv[1], sys.argv[2:]
B = 8192
def read(t, f):
    v = array.array(t); b = open(f, 'rb').read(); v.frombytes(b); return v
rank = read('I', 'data/H3.rank') if os.path.exists('data/H3.rank') else None
parts = [('top 4096', 0, 4096), ('to 8192', 4096, 8192), ('to 16384', 8192, 16384), ('to 32768', 16384, 32768), ('unknown', 32768, 2 ** 32)]
def have(n): return {s for s in '123' if os.path.exists(f'err/{n.replace("{}", s)}.H3')}
def seeds(n, other): return [n.replace('{}', s) for s in sorted(have(n) & have(other))] if '{}' in n and '{}' in other else [n]  # only those that both have
def sums(n, v, other):
    out = None
    for x in seeds(n, other):
        e = read('f', f'err/{x}.{v}')
        rows = [sum(e[i:i + B]) for i in range(0, len(e), B)]
        if v == 'H3' and rank is not None:
            rows = [[t] + [0.0] * 5 for t in rows]
            for i, (r, q) in enumerate(zip(rank, e)):
                rows[i // B][1 + (r >= 4096) + (r >= 8192) + (r >= 16384) + (r >= 32768)] += q
        else: rows = [[t] for t in rows]
        out = rows if out is None else [[a + b for a, b in zip(x, y)] for x, y in zip(out, rows)]
    k = len(seeds(n, other)); return [[x / k for x in r] for r in out]
def gain(b, a, c):
    n = len(b); R = random.Random(1); z = []
    for _ in range(1000):
        i = [R.randrange(n) for _ in range(n)]; p = sum(b[j][c] for j in i); z.append(100 * (1 - sum(a[j][c] for j in i) / p) if p else 0)
    z.sort(); return f'{100 * (1 - sum(x[c] for x in a) / sum(x[c] for x in b)):+.2f} [{z[25]:+.2f}, {z[974]:+.2f}]'
res = {(f'{l[0]}-s{l[1]}-h{l[2]}-{l[3]}'): [float(x) for x in l[4:7]] for l in (x.rstrip().split('\t') for x in open('results.tsv'))}
mean = lambda n, i, o: sum(res[x][i] for x in seeds(n, o)) / len(seeds(n, o))
for v in ('H3', 'val-g13'):
    for a in arms:
        b, x = sums(base, v, a), sums(a, v, base); print(v, a, len(seeds(a, base)), 'seeds', gain(b, x, 0))
        if v == 'H3' and rank is not None: print('   ', ' | '.join(f'{n} {gain(b, x, i + 1)}' for i, (n, _, _) in enumerate(parts)))
for a in arms:
    t, h = (100 * (1 - mean(a, i, base) / mean(base, i, a)) for i in (0, 1)); print(f'{a}: training {t:+.2f}, H {h:+.2f}, gap {t - h:.2f}')
