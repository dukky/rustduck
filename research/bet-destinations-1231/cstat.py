"""cstat.py DIR SEEDS(1,2) H BASE ARM...: co-trained nets. Error x1e4 of BASE and what each arm takes off it, in %, seeds averaged; T held-out Lc0 positions (bootstrap by 400 records), J judged quiet positions, N tree nodes (by opening).
Then each arm as a share of the relation step (pst to rel, same seeds), T."""
import sys, os, numpy as np
D, seeds, h, base, arms = sys.argv[1], sys.argv[2].split(','), sys.argv[3], sys.argv[4], sys.argv[5:]
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); rng = np.random.default_rng(1)
def scale(v, y):
    lo, hi = 5e-4, 5e-2; g = .618; f = lambda k: ((sg(v * k) - y) ** 2).mean()
    for _ in range(30):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return (lo + hi) / 2
H = np.loadtxt(f'{D}/held.txt'); S = {'T': (H[:, 4], H[:, 5] > 0, H[:, 2])}
for n in 'JN': t = np.array([float(l.split('\t')[0]) for l in open(f'{D}/{n}.tsv')]); S[n] = (t, np.loadtxt(f'{D}/{n}.tac') > 0, np.arange(len(t)) if n == 'J' else np.array([int(l.split('\t')[0]) for l in open(f'{D}/Nfull.tsv')]))
def errs(a, n): t = S[n][0]; o = []; [o.append((sg(v * scale(v, t)) - t) ** 2) for v in (np.loadtxt(f'{D}/{a}.h{h}.s{s}.{n}') for s in seeds)]; return np.array(o)
need = list(dict.fromkeys([base, 'pst', 'rel'] + arms)); need = [a for a in need if all(os.path.exists(f'{D}/{a}.h{h}.s{s}.T') for s in seeds)]
print('gain over', base, '| ' + ' '.join(['T all', '| T quiet', '| J all', '| J quiet', '| N all']), '| by seed on T, J')
E = {n: {a: errs(a, n) for a in need} for n in 'TJN'}; W = {}
for a in need:
    o = []
    for n, m in (('T', 0), ('T', 1), ('J', 0), ('J', 1), ('N', 0)):
        k = ~S[n][1] if m else np.ones(len(S[n][0]), bool); b, x = E[n][base].mean(0)[k], E[n][a].mean(0)[k]
        if a == base: o.append('%.3f' % (1e4 * b.mean())); continue
        if (n, m) not in W: u, i = np.unique(S[n][2][k], return_inverse=True); W[n, m] = i, rng.multinomial(len(u), np.ones(len(u)) / len(u), 500), len(u)
        i, w, nu = W[n, m]; g = 100 * (1 - (w @ np.bincount(i, x, nu)) / (w @ np.bincount(i, b, nu))); o.append('%+.2f [%+.2f, %+.2f]' % (100 * (1 - x.mean() / b.mean()), *np.percentile(g, [2.5, 97.5])))
    by = '' if a == base else ' '.join('%+.2f/%+.2f' % tuple(100 * (1 - E[n][a][s].mean() / E[n][base][s].mean()) for n in 'TJ') for s in range(len(seeds)))
    sh = ''
    if a not in (base, 'pst') and {'pst', 'rel'} <= set(need):
        i, w, nu = W['T', 0]; q = lambda e: w @ np.bincount(i, e.mean(0), nu); T = E['T']; r = (q(T[base]) - q(T[a])) / (q(T['pst']) - q(T['rel'])); sh = '| share of the relation step %.0f%% [%.0f, %.0f]' % (100 * (T[base].mean() - T[a].mean()) / (T['pst'].mean() - T['rel'].mean()), *(100 * np.percentile(r, [2.5, 97.5])))
    print('%-20s' % a, ' | '.join(o), '|', by, sh)
