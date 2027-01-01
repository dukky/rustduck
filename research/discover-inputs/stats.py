"""stats.py [SUFFIX]: gain of each fit in % of its base's loss on H and V, with 95% by bootstrap over stretches of 4,096 positions (games are about 100)."""
import array, random, sys, os
def rd(p):
    a = array.array('d'); a.frombytes(open(p, 'rb').read()); return [sum(a[i:i + 8]) for i in range(0, len(a), 8)]
def gain(x, y, n=1000, z=None):
    """100 (1 - y / x), paired; z: a control whose gain over x is taken off (y and z against x)."""
    r = random.Random(1); k = len(x); z = z or x
    f = lambda ix: 100 * (sum(z[i] for i in ix) - sum(y[i] for i in ix)) / sum(x[i] for i in ix)
    b = sorted(f(r.choices(range(k), k=k)) for _ in range(n)); return f(range(k)), b[int(.025 * n)], b[int(.975 * n)]
if __name__ == '__main__':
    for l in open('fits.tsv'):
        a, mode, size, m, _, base, *_ = l.rstrip('\n').split('\t')
        if mode == '-': continue
        tag = '-plant' + a.split('-plant')[1] if '-plant' in a else ''
        out = []
        for v in 'Hv':
            b = rd(f'blocks/base-{base}{tag}.{v}'); y = rd(f'blocks/{a.replace(":", "_")}-{mode}-{size}-{m}.{v}'); z = None
            c = 'base_' + base if mode == 'all' else 'base_head8' if base.startswith('h16') else ''
            if c and not a.startswith('base:'): z = rd(f'blocks/{c}{tag}-{mode}-{size}-{m}.{v}')
            out.append('%+.2f [%+.2f, %+.2f]' % gain(b, y, 300, z))
        print(f'{a:28}{mode:4}{size:6}{m:>4}M  {out[0]:26}{out[1]}')
