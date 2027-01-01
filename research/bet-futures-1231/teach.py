"""teach.py MAIN K NETS KIND: test 2. Nets of an arm are compared by the mean over seeds of their error, 95% by game."""
import sys, glob
import numpy as np
from lib import *
from nets import planted, paired, pairs_of
name, K, nets, kind = sys.argv[1], float(sys.argv[2]), sys.argv[3], sys.argv[4]
r, _ = load(name); r = np.array(r); J = judges(name, len(r)); tgt = J.mean(1); own = logistic(r['deep'] / K); pl = planted(r); pp = paired(r['board'], pairs_of(np.asarray(load('L')[0]['board'])))[0]
use = ~np.isnan(tgt) & (r['check'] == 0) & (r['replies'] > 0); pair = np.repeat(use[::2] & use[1::2], 2); game = r['game']
calm = use & (abs(r['quiet'] - r['eval'] / 2) <= 20); runs = {}
for f in glob.glob(f'{nets}/{kind}:*.npz'):
    _, arm, size, seed, lam = f.split('/')[-1][:-4].split(':')
    if arm not in ('ev', 'evshuf'): runs.setdefault((arm, int(size), float(lam)), {})[int(seed)] = np.load(f)
# one scale for the judges for all arms: fitted on the plain arm at full size
ref = next(v for k, v in runs.items() if k[0] == 'score' and k[1] == 1); z = np.mean([a['s'] for a in ref.values()], 0); ks = np.arange(.6, 1.8, .02)
sc = ks[np.argmin([np.mean((logistic(z[use] * k) - tgt[use]) ** 2) for k in ks])]; print(f'{use.sum()} children, scale of logits for the judges {sc:.2f}')
def err(a, arm, how):
    s = a['s'].astype('f8'); e = np.full(len(s), np.nan); shift = pl if arm.startswith('pl') else pp if arm.startswith('pp') else 0
    if how == 'judges': e[use] = ((logistic(s * sc) - np.clip(tgt + shift, 0, 1)) ** 2)[use]
    if how == 'quiet': e[calm] = ((logistic(s * sc) - np.clip(tgt + shift, 0, 1)) ** 2)[calm]
    if how == 'own': e[use] = ((logistic(s) - np.clip(own + shift, 0, 1)) ** 2)[use]
    if how == 'gap':
        p = logistic(s * sc); q = np.clip(tgt + shift, 0, 1); x = (p[::2] - p[1::2]) - (q[::2] - q[1::2]); e[::2] = np.where(pair[::2], x ** 2, np.nan)
    if how == 'choice':
        p, q = s, np.clip(tgt + shift, 0, 1); a_ = p[::2] <= p[1::2]; e[::2] = np.where(pair[::2], np.where(a_, q[::2], q[1::2]) - np.minimum(q[::2], q[1::2]), np.nan)
    return e
print(f'{calm.sum()} quiet children')
for how in ('judges', 'quiet', 'own', 'gap', 'choice'):
    E = {k: {s: err(a, k[0], how) for s, a in v.items()} for k, v in runs.items()}; M = {k: np.mean(list(v.values()), 0) for k, v in E.items()}
    print(f'\n== {how}: mean error x 10,000 (each seed)')
    for k in sorted(M): print(f'  {k[0]:9} 1/{k[1]:<2} weight {k[2]:<4} {1e4 * np.nanmean(M[k]):8.2f}  ', ' '.join(f'{1e4 * np.nanmean(E[k][s]):.2f}' for s in sorted(E[k])))
    def gain(b, a):  # share of b's error that a saves
        ok = ~np.isnan(M[b]); return boot((M[b] - M[a])[ok], M[b][ok], game[ok])
    def of(arm, size):  # the weight with the least held-out score loss, among those with most seeds
        c = [k for k in runs if k[0] == arm and k[1] == size]; n = max(map(lambda k: len(runs[k]), c), default=0)
        return min((k for k in c if len(runs[k]) == n), key=lambda k: np.mean([a['best'][0] for a in runs[k].values()]), default=None)
    print('  weight taken:', ' '.join(f'{a}:1/{z}:{of(a, z)[2]}' for a in ('events', 'shuffled', 'present', 'plbits', 'ppbits', 'ppshuf') for z in (16, 4, 1) if of(a, z)))
    pr = lambda t, x: print(f'  {t}: {100 * x[0]:+.2f}% [{100 * x[1]:+.2f}, {100 * x[2]:+.2f}]')
    if of('score', 4): x = gain(of('score', 4), of('score', 1)); pr('score, 1/4 to all (two doublings)', x)
    if of('score', 16): pr('score, 1/16 to 1/4 (two doublings)', gain(of('score', 16), of('score', 4)))
    for size in (16, 4, 1):
        for a, b in (('events', 'score'), ('events', 'shuffled'), ('events', 'present'), ('present', 'score'), ('shuffled', 'score'), ('plbits', 'plscore'), ('ppbits', 'ppscore'), ('ppbits', 'ppshuf'), ('ppshuf', 'ppscore')):
            if of(a, size) and of(b, size): pr(f'1/{size} {a} over {b}', gain(of(b, size), of(a, size)))
