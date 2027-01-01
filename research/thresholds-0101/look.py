import sys; from rd import *
a, v, n = rd(*sys.argv[1:]); f = a['raw'].astype(float); ce = f + a['corr']; t = a['thr'].astype(float); v2 = a['v2'].astype(float); q = a['noisy'] == 0
print(len(a), 'quiet', q.sum(), 'games', len(set(a['game'])), 'kinds', np.bincount(a['kind']))
print('corr sd', a['corr'].std(), 'mean |corr|', abs(a['corr']).mean())
for nm, w in (('stand pat quiet', q & (a['kind'] == 0)), ('rfp quiet', q & (a['kind'] > 0)), ('stand pat noisy', ~q & (a['kind'] == 0)), ('rfp noisy', ~q & (a['kind'] > 0))):
    k = np.polyfit(f[w], np.clip(v[w], -3000, 3000), 1)
    D = sg(v[w]) - sg(t[w]); cut = ce[w] >= t[w]
    print(nm, w.sum(), 'slope %.3f shift %.1f' % tuple(k), 'mean v-f %.1f' % (v[w] - f[w]).mean(), 'sq err x1e4: raw %.1f corrected %.1f' % (1e4 * ((sg(f[w]) - sg(v[w])) ** 2).mean(), 1e4 * ((sg(ce[w]) - sg(v[w])) ** 2).mean()),
          'cuts %.1f%%' % (100 * cut.mean()), 'wrong %.1f%%' % (100 * (cut != (D >= 0)).mean()), 'false cut cost %.2f missed cost %.2f (x100 per node)' % (100 * (-D * (cut & (D < 0))).mean(), 100 * (D * (~cut & (D > 0))).mean()), '|f-t| quantiles', np.percentile(abs(ce[w] - t[w]), [10, 25, 50, 75, 90]).round())
    u = w & (v2 > -32000)
    if u.sum(): print('   label noise: err of label vs second %.1f, of net vs second %.1f' % (1e4 * ((sg(v[u]) - sg(v2[u])) ** 2).mean(), 1e4 * ((sg(f[u]) - sg(v2[u])) ** 2).mean()), 'same side of thr, |D|>.02: %.1f%%' % (100 * ((v[u] >= t[u]) == (v2[u] >= t[u]))[abs(sg(v[u]) - sg(t[u])) > .02].mean()))
