"""rec.py: the records futures.rs writes. All scores are for the child's side to move (low = good for the mover)."""
import numpy as np
D = np.dtype([('key', '<u8'), ('game', '<u4'), ('ply', '<u2'), ('which', 'u1'), ('check', 'u1'), ('cap', 'u1'), ('replies', 'u1'),
              ('plies', 'u1'), ('promo', 'u1'), ('frm', 'u1'), ('to', 'u1'),
              ('pick', '<i2'), ('eval', '<i2'), ('quiet', '<i2'), ('see', '<i2'), ('worst', '<i2'), ('s', '<i2', 4), ('after', '<i2'),
              ('long', '<i2'), ('deep', '<i2'), ('line', '<u2', 4), ('res', '<i2'), ('clock', '<u2'), ('castle', 'u1'), ('pad', 'u1', 5),
              ('board', 'u1', 64), ('ev', '<u2', 64), ('now', '<u2', 64)])
assert D.itemsize == 384
def load(name):
    r = np.memmap(name + '.rec', D, 'r'); x = np.memmap(name + '.x', 'u1', 'r').reshape(-1, 1024)
    assert len(r) == len(x) and (r['which'][::2] == 0).all() and (r['which'][1::2] == 1).all()
    return r, x
