"""headroom.py MAIN K: after the fact. Is the small headroom of the true events real, or the chooser's fault? Few summed features, and what they say by themselves."""
import sys
from choose import *
name, K = sys.argv[1], float(sys.argv[2])
if __name__ == '__main__':
    r, _ = load(name); r = np.array(r); J = judges(name, len(r)); over = r['replies'] == 0; J[over] = np.where(r['check'][over] == 1, 0., .5)[:, None]
    z = np.load('choose.npz'); mv = 1 - J; own = 1 - logistic(r['deep'] / K); dv = own[::2] - own[1::2]; group = z['game']; fold = np.array([(int(g) * 2654435761) % 2**32 % 5 for g in group])
    b = r['board']; ev = bits(r['ev'], 10); sgn = np.where(b > 6, 1, np.where(b > 0, -1, 0)).astype('f4'); w = WT[b]  # + = the mover's (the child's opponent)
    # change of material along the line, seen by the mover; promotions missing
    mat = [-(ev[..., j] * sgn * w).sum(1) for j in (0, 5)]; few = np.stack(mat + [(ev[..., j] * (b > 6)).sum(1) for j in range(1, 10) if j != 5] + [(ev[..., j] * (b <= 6) * (b > 0)).sum(1) for j in range(1, 10) if j != 5], 1).astype('f4')
    q = 1 - logistic(r['quiet'] / K); res = own - q
    for p, x in zip((2, 4), mat): print(f'material change by ply {p}: not 0 in {100 * (x != 0).mean():.0f}%, correlation with (deep value - quiescence) {np.corrcoef(x, res)[0, 1]:+.3f}; of pairs, with the difference {np.corrcoef(x[::2] - x[1::2], res[::2] - res[1::2])[0, 1]:+.3f}')
    base = base_features(r, K); rng = np.random.default_rng(4); c = cells(r, K); a = np.lexsort((rng.random(len(c)), c)); y = np.lexsort((rng.random(len(c)), c)); sh = few.copy(); sh[a] = few[y]
    s4 = scores(*r['s'].T, r['after'])(K); pc = np.stack(mat, 1).astype('f4')
    arms = {'base': base, 'material along the line': np.hstack([base, pc]), 'few true': np.hstack([base, few]), 'few shuffled': np.hstack([base, sh]), 'few true, no base': few, 's4': np.hstack([base, s4]), 's4+few true': np.hstack([base, s4, few]), 'end of line, quiescence': np.hstack([base, scores(r['after'])(K)])}
    with Pool(int(os.environ.get('P', 4))) as pool: got = dict(pool.imap_unordered(work, [(k, v, dv, fold) for k, v in arms.items()]))
    d0, d1 = mv[::2, 0] - mv[1::2, 0], mv[::2, 1] - mv[1::2, 1]; d = (d0 + d1) / 2
    lost = lambda c: (np.where(d0 > 0, 1, -1) * d1 / 2 + np.where(d1 > 0, 1, -1) * d0 / 2 - np.where(c >= 0, 1, -1) * d) / 2
    L = lost(got['base'])
    for k in arms: m = boot(L - lost(got[k]), L, group); print(f'{k} | {100 * lost(got[k]).mean():.3f} | {100 * m[0]:+.1f} [{100 * m[1]:+.1f}, {100 * m[2]:+.1f}]')
    for a, b_ in (('few true', 'few shuffled'), ('s4+few true', 's4')): m = boot(lost(got[b_]) - lost(got[a]), L, group); print(f'{a} over {b_}: {100 * m[0]:+.1f} [{100 * m[1]:+.1f}, {100 * m[2]:+.1f}]')
