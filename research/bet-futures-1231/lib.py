"""lib.py: loading, expected score, features, groups for shuffles."""
import glob, os
import numpy as np
from rec import load, D
WT = np.array([0, 1, 3, 3, 5, 9, 0, 1, 3, 3, 5, 9, 0], 'f4')
PH = np.array([0, 0, 1, 1, 2, 4, 0, 0, 1, 1, 2, 4, 0], 'i4')
def logistic(z): return 1 / (1 + np.exp(-np.clip(z, -60, 60)))
def judges(name, n):
    """expected score of the child's side to move by both judges; scales from an earlier study."""
    v = np.full((n, 2), np.nan)
    for f in glob.glob(name + '.j[0-9]*'):
        for l in open(f):
            i, a, b = l.split()
            if a != 'None': v[int(i)] = int(a), int(b)
    return logistic(v / np.array([82., 88.]))
def fit_scale(s, res):
    """K of 1 / (1 + exp(-s / K)) against game results (1, 0, -1 for the side to move)."""
    y = (res + 1) / 2; s = s.astype('f8'); ks = np.arange(60, 500, 2.)
    return float(ks[np.argmin([np.mean((logistic(s / k) - y) ** 2) for k in ks])])
def bits(m, n): return (m[..., None] >> np.arange(n, dtype='u2') & 1).astype('u1')
def phase(b): return np.minimum(PH[b].sum(1), 24)
def cells(r, K):
    e = logistic(r['s'][:, 0] / K)
    return (phase(r['board']) // 9) * 5 + np.digitize(e, [.2, .4, .6, .8])
def summary(board, flags):
    """flags n x 64 x k (0/1 or probabilities), summed by the 12 kinds of piece -> n x 12k"""
    n, _, k = flags.shape; out = np.zeros((n, 13 * k), 'f4'); rows = np.arange(n)[:, None] * 13 + board
    for j in range(k): out[:, j * 13:(j + 1) * 13] = np.bincount(rows.ravel(), flags[..., j].astype('f8').ravel(), n * 13).reshape(n, 13)
    keep = [j * 13 + c for j in range(k) for c in range(1, 13)]
    return out[:, keep]
def base_features(r, K):
    b = r['board']; mat = np.stack([(b == c).sum(1) for c in range(1, 13)], 1).astype('f4'); ph = phase(b)[:, None] / 24
    one = lambda v, k: np.eye(k, dtype='f4')[np.minimum(v, k - 1)]
    mover = b[np.arange(len(b)), r['to']]  # after the move the piece stands there, the opponent's of the child
    ex = lambda s: logistic(s / K)[:, None].astype('f4'); sc = lambda s: np.clip(s, -1500, 1500)[:, None] / 400
    ev, q = r['eval'] / 2, r['quiet'].astype('f4')
    return np.hstack([mat, ph, r['check'][:, None], one(r['cap'], 6), one(r['promo'], 6), one(np.maximum(mover, 6) - 6, 7), sc(r['see']), sc(r['worst']), (r['see'] < 0)[:, None],
                      np.minimum(r['replies'], 60)[:, None] / 30, summary(b, bits(r['now'], 10)), ex(ev), sc(ev), ex(q), sc(q), ex(q) * ph]).astype('f4')
def scores(*cols):
    return lambda K: np.hstack([np.hstack([logistic(c / K)[:, None], np.clip(c, -1500, 1500)[:, None] / 400]) for c in cols]).astype('f4')
def boot(num, den, game, n=4000, seed=1):
    """share num / den summed, 95% by game"""
    _, g = np.unique(game, return_inverse=True); a, b = np.bincount(g, num), np.bincount(g, den); k = len(a); rng = np.random.default_rng(seed)
    w = np.array([np.bincount(rng.integers(0, k, k), minlength=k) for _ in range(n)]) if k < 6000 else None
    if w is None:
        v = []
        for _ in range(n):
            c = np.bincount(rng.integers(0, k, k), minlength=k); v.append((c @ a) / (c @ b))
        v = np.array(v)
    else: v = (w @ a) / (w @ b)
    return a.sum() / b.sum(), *np.percentile(v, [2.5, 97.5])
