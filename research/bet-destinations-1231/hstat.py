"""hstat.py DIR PRE ARM...: small layers of the shipped net trained on, with and without counts. Error x1e4 of `base` (trained on without counts) and what each arm takes off it in %; first line: the shipped net itself against base."""
import sys, os, numpy as np
D, pre, arms = sys.argv[1], sys.argv[2].strip('-') and sys.argv[2], sys.argv[3:]
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); lg = lambda t: np.log(np.clip(t, 1e-4, 1 - 1e-4) / (1 - np.clip(t, 1e-4, 1 - 1e-4))); rng = np.random.default_rng(1)
def scale(v, y):
    lo, hi = 5e-4, 5e-2; g = .618; f = lambda k: ((sg(v * k) - y) ** 2).mean()
    for _ in range(30):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return (lo + hi) / 2
H = np.loadtxt(f'{D}/held.txt'); nT = len(H); J = np.array([float(l.split('\t')[0]) for l in open(f'{D}/J.tsv')]); N = np.array([float(l.split('\t')[0]) for l in open(f'{D}/N.tsv')])
cut = {'T': slice(0, nT), 'J': slice(nT, nT + len(J)), 'N': slice(nT + len(J), None)}; pl = np.loadtxt(f'{D}/{pre}plant.txt') if os.path.exists(f'{D}/{pre}plant.txt') else None
S = {'T': (H[:, 4], H[:, 5] > 0, H[:, 2]), 'J': (J, np.loadtxt(f'{D}/J.tac') > 0, np.arange(len(J))), 'N': (N, np.loadtxt(f'{D}/N.tac') > 0, np.array([int(l.split('\t')[0]) for l in open(f'{D}/Nfull.tsv')]))}
if pl is not None: S = {n: (sg(lg(t) + pl[cut[n]]), a, b) for n, (t, a, b) in S.items()}
def err(a, n): v = np.loadtxt(f'{D}/{pre}{a}')[cut[n]]; t = S[n][0]; return (sg(v * scale(v, t)) - t) ** 2
A = ['base.end', 'base.start'] + [a + '.end' for a in arms]; W = {}; print('%-22s' % '', ' | '.join(['T all', 'T quiet', 'J all', 'J quiet', 'J tactical', 'N all', 'N quiet'])); 
E = {(a, n): err(a, n) for a in A for n in 'TJN'}
for a in A:
    o = []
    for n, m in (('T', 0), ('T', 1), ('J', 0), ('J', 1), ('J', 2), ('N', 0), ('N', 1)):
        k = [np.ones(len(S[n][0]), bool), ~S[n][1], S[n][1]][m]; b, x = E['base.end', n][k], E[a, n][k]
        if a == 'base.end': o.append('%.3f' % (1e4 * b.mean())); continue
        if (n, m) not in W: u, i = np.unique(S[n][2][k], return_inverse=True); W[n, m] = i, rng.multinomial(len(u), np.ones(len(u)) / len(u), 400), len(u)
        i, w, nu = W[n, m]; g = 100 * (1 - (w @ np.bincount(i, x, nu)) / (w @ np.bincount(i, b, nu))); o.append('%+.2f [%+.2f, %+.2f]' % (100 * (1 - x.mean() / b.mean()), *np.percentile(g, [2.5, 97.5])))
    print('%-22s' % a, ' | '.join(o))
