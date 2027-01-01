import numpy as np
D = np.dtype([('occ','<u8'),('nib','u1',16),('sc','<i2'),('res','u1'),('stm','u1'),('pad','u1',4),('game','<u4'),('raw','<i2'),('corr','<i2'),('thr','<i2'),('v2','<i2'),('kind','u1'),('noisy','u1'),('clock','u1'),('ply','u1')])
sg = lambda x: 1 / (1 + np.exp(-np.clip(np.asarray(x, float) / 400, -40, 40)))
def rd(*f):
    a = np.concatenate([np.fromfile(x, D) for x in f]); v = a['sc'].astype(float) * np.where(a['stm'] == 1, -1, 1)
    n = np.unpackbits(a['occ'].copy().view(np.uint8).reshape(-1, 8), axis=1).sum(1).astype(int)
    return a, v, n
