"""compare.py BASE ARM... (names in err/ without .H): less error than BASE in %, 95% by resampling blocks of 2,000 positions (games lie together),
on both sets; then on H by how common the rarest pattern of a position is (data/H.rank from `lines-rank`)."""
import os, sys
import numpy as np
base, arms = sys.argv[1], sys.argv[2:]
rng = np.random.default_rng(1)
def gain(b, a, m=None):
    n = len(b) // 2000 * 2000; w = np.ones(n) if m is None else m[:n].astype(float)
    s = lambda x: (x[:n].astype(float) * w).reshape(-1, 2000).sum(1)
    sb, sa = s(b), s(a); k = rng.integers(0, len(sb), (2000, len(sb)))
    r = 100 * (1 - sa[k].sum(1) / sb[k].sum(1)); lo, hi = np.percentile(r, [2.5, 97.5])
    return f'{100 * (1 - sa.sum() / sb.sum()):+.2f} [{lo:+.2f}, {hi:+.2f}]'
rank = np.fromfile('data/H.rank', dtype='<u4') if os.path.exists('data/H.rank') else None
parts = [('top 4096', 0, 4096), ('to 8192', 4096, 8192), ('to 16384', 8192, 16384), ('to 32768', 16384, 32768), ('unknown', 32768, 2 ** 32)]
for v in ('H', 'val-g13'):
    b = np.fromfile(f'err/{base}.{v}', dtype='<f4')
    for a in arms:
        x = np.fromfile(f'err/{a}.{v}', dtype='<f4'); print(v, a, gain(b, x))
        if v == 'H' and rank is not None:
            print('   ', ' | '.join(f'{n} ({100 * np.mean((rank >= lo) & (rank < hi)):.0f}%) {gain(b, x, (rank >= lo) & (rank < hi))}' for n, lo, hi in parts))
