"""judge.py CONTROL ARM: gain in percent from the block files NAME.13 and NAME.19 of `eval --blocks` (512 positions a block): each set alone and both as one (V),
95% from blocks of 8,192 neighbouring positions drawn again. Reads like research/net-pairs/judge.py on net-pairs-0101."""
import array, random, sys
def load(f):
    v = array.array('d', open(f, 'rb').read()); return [sum(v[i:i + 16]) for i in range(0, len(v), 16)]
def gain(x, y):
    n, r, z = len(x), random.Random(1), []
    for _ in range(2000):
        i = [r.randrange(n) for _ in range(n)]; p = sum(x[j] for j in i); z.append(100 * (p - sum(y[j] for j in i)) / p)
    z.sort(); return f'{100 * (sum(x) - sum(y)) / sum(x):+.2f} [{z[50]:+.2f}, {z[1949]:+.2f}]'
a, b = ([load(f'{n}.{k}') for k in ('13', '19')] for n in sys.argv[1:3]); assert [len(x) for x in a] == [len(x) for x in b]
print(f'{sys.argv[2]} over {sys.argv[1]}: V {gain(a[0] + a[1], b[0] + b[1])}  (g13 {gain(a[0], b[0])}, g19 {gain(a[1], b[1])})')
