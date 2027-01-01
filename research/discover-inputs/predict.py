"""predict.py > predictions.tsv: every prediction and every rival, for a comparison that somebody else makes. Gains in % of the base's loss; twin = the same facts from a position of another game with the same material and kings."""
from stats import rd, gain
# active facts a side (19,181 positions of val-g13), rows, columns a row (a quarter of 64 for the L forms; 16 sums for the S forms)
F = {'rel': (20.15, 75040, 64), 'pairs': (12.42, 906, 64), 'xray': (6.24, 55296, 64), 'files-M': (11.30, 72, 64), 'files-L': (11.30, 72, 16), 'files-S': (11.30, 72, 16), 'king-L': (6.56, 76, 16), 'mob-L': (6.87, 256, 16), 'loose-L': (0.39, 60, 16), 'ctrl-L': (48.90, 320, 16),
     'bundle-L': (74.01, 784, 16), 'all-S': (25.11, 464, 16), 'pairs4': (12.42, 906, 16), 'pairs4+files-R': (23.72, 978, None), 'pairs+files-M': (23.72, 978, 64), 'heads16': (None, None, None), 'wings-H': (None, None, None), 'rams-H': (None, None, None)}
b = {}
def blocks(n, v):
    if (n, v) not in b: b[n, v] = rd(f'blocks/{n}.{v}')
    return b[n, v]
print('arm\tsingle\tB_raw_H\tlow\thigh\tB_raw_V\tB_less_head_H\tB_less_head_V\tB_less_twin_H\tlow\thigh\tB_less_twin_V\tactive\trows\trows_x_columns')
for i, (a, (act, rows, cols)) in enumerate(F.items()):
    base = 'pst' if a == 'rel' else 'h16count' if a == 'heads16' else 'h16twice' if a in ('wings-H', 'rams-H') else 'base'; c = []
    for v in 'Hv':
        x, y = blocks('base-' + base, v), blocks(f'{a}-new-small-30', v); hx, hy = blocks('base-base', v), blocks('base_head8-new-small-30', v)
        raw, head = gain(x, y, 400), gain(hx, hy, 2)[0]; tw = None
        if i < 10: tw = gain(x, y, 400, blocks(f'twin-{a}-new-small-30', v))
        c.append((raw, raw[0] - head, tw))
    f = lambda x: 'nan' if x is None else f'{x:.3f}'
    h, v = c; t = h[2] or (None,) * 3
    print('\t'.join([a, '1' if i < 10 else '0', *map(f, h[0]), f(v[0][0]), f(h[1]), f(v[1]), *map(f, t), f(v[2][0] if v[2] else None), f(act), str(rows), str(rows * cols) if cols else 'nan']))
