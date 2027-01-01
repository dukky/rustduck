"""make.py OUT SEED FILES: the quiet positions of collected files as trainer records (32 bytes, threshold and gain in the padding), in random order:
OUT.real.bin, OUT.swap.bin, OUT.plant.bin. All three have the same positions, order and labels.
Labels are recentred: the mean of (deep value - static value), in expected score, within each group of static value (40) and pieces (8) is taken out. The search is tuned to that mean (moving all
its margins has lost games before), so the nets are taught only what differs between positions. What a cut is worth is counted the same way, from the corrected value.
swap: each position gets the distance to the threshold (after its own correction) of another one of like static value, pieces and kind (stand pat, reverse futility depth 1, deeper).
plant: made-up thresholds, close to the value where a queen is on the board for the side to move only, far elsewhere: a case where the threshold term must help.
weak: the same with as many near thresholds as the real ones have (added after the first arms had been graded)."""
import sys; from rd import *
out, seed = sys.argv[1], int(sys.argv[2]); a, v, n = rd(*sys.argv[3:]); w = a['noisy'] == 0; a, v, n = a[w], v[w], n[w]; r = np.random.default_rng(seed)
f = a['raw'].astype(float); co = a['corr'].astype(float); d = a['thr'] - co - f
q = np.searchsorted(np.quantile(f, np.linspace(0, 1, 41)[1:-1]), f); g0 = q * 8 + np.minimum((n - 2) // 4, 7)
m = np.bincount(g0, sg(v) - sg(f), 320) / np.maximum(np.bincount(g0, minlength=320), 1); m[np.bincount(g0, minlength=320) < 200] = (sg(v) - sg(f)).mean()
y = np.clip(sg(v) - m[g0], 2e-4, 1 - 2e-4); sc = np.round(400 * np.log(y / (1 - y))) * np.where(a['stm'] == 1, -1, 1); print('mean taken out %.4f, left %.4f' % (m[g0].mean(), (y - sg(f)).mean()))
m2 = np.bincount(g0, sg(v) - sg(f + co), 320) / np.maximum(np.bincount(g0, minlength=320), 1); m2[np.bincount(g0, minlength=320) < 200] = (sg(v) - sg(f + co)).mean(); yc = sg(v) - m2[g0]; print('the same after the correction history %.4f' % m2[g0].mean())
def write(nm, d, co, order, yc=yc):
    th = np.clip(np.round(f + d), -32000, 32000).astype('<i2'); th[th == 0] = 1; gain = np.round(20000 * (yc - sg(f + d + co))).astype('<i2')
    b = np.zeros((len(a), 32), np.uint8); b[:, :28] = a.copy().view(np.uint8).reshape(len(a), 48)[:, :28]; b[:, 24:26] = sc.astype('<i2').view(np.uint8).reshape(-1, 2)
    b[:, 28:30] = th.view(np.uint8).reshape(-1, 2); b[:, 30:32] = gain.view(np.uint8).reshape(-1, 2); b[order].tofile(nm); return gain
def plant(a, f, r):
    nib = np.stack([a['nib'] & 15, a['nib'] >> 4], 2).reshape(len(a), 32); k = np.arange(32) < n[:, None]; has = lambda c: ((nib == 4 + 8 * c) & k).any(1); c = a['stm'].astype(int)
    return np.where(has(0) * (c == 0) + has(1) * (c == 1) > 0, r.normal(size=len(a)) * 30, 600. * r.choice([-1, 1], len(a)))
order = r.permutation(len(a)); g0_ = write(out + '.real.bin', d, co, order)
g = g0 * 3 + np.minimum(a['kind'], 2); i = np.lexsort((r.random(len(a)), g)); j = np.arange(len(a)); s = np.sort(g); cut = np.r_[0, np.flatnonzero(np.diff(s)) + 1, len(a)]
for x, z in zip(cut, cut[1:]): j[i[x:z]] = i[x:z][np.roll(np.arange(z - x), 1)]     # i is in random order within a group: each takes its neighbour's
g1 = write(out + '.swap.bin', d[j], co, order)
if len(a) < 5e6:
    dp = plant(a, f, r); write(out + '.plant.bin', dp, 0 * co, order, y)
    weak = np.where((abs(dp) < 300) & (r.random(len(a)) < .55), 600. * r.choice([-1, 1], len(a)), dp); print('weak plant: within 50 units %.3f' % (abs(weak) < 50).mean()); write(out + '.weak.bin', weak, 0 * co, order, y)
print(len(a), 'records;', len(cut) - 1, 'groups; own threshold kept', (j == np.arange(len(a))).sum(), '; within 50 units', (abs(d) < 50).mean(), (abs(d[j]) < 50).mean(), '; gain sd', g0_.std() / 20000, g1.std() / 20000)
# is a threshold's nearness, or the truth's side, foretold by more than value and phase? Mean |gain| weighted pulls, real against swapped
b = np.exp(-.5 * (d / 50) ** 2); b1 = np.exp(-.5 * (d[j] / 50) ** 2); print('pull at the start: real %.5f, swapped %.5f (mean bell x gain), absolute %.5f %.5f' % ((b * g0_).mean() / 2e4, (b1 * g1).mean() / 2e4, (b * abs(g0_)).mean() / 2e4, (b1 * abs(g1)).mean() / 2e4))
