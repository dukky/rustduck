import numpy as np, os
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
def best(v, t):
    lo, hi = 5e-4, 5e-2; g = .618; f = lambda k: ((sg(v * k) - t) ** 2).mean()
    for _ in range(30):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return f((lo + hi) / 2)
J = np.array([float(l.split('\t')[0]) for l in open('e/J.tsv')]); N = np.array([float(l.split('\t')[0]) for l in open('e/N.tsv')])
print('%-16s %8s %8s %8s  x1e4; better readout by tune' % ('', 'T lc0', 'J', 'N'))
for net, pre, arms in (('mat', 'mat-', ['base', 'mob', 'pst:16', 'pst:64', 'pst:256', 'prefix:12', 'prefix:24', 'prefix:48', 'deep']), ('hce', 'hce-', ['base']), ('old', 'old-', ['base']), ('new', 'new-', ['base'])):
    H = np.loadtxt(f'e/{pre}held.txt'); te, tu = (H[:, 0] == 2) & (H[:, 1] == 1), (H[:, 0] == 1) & (H[:, 1] == 1)
    for a in arms:
        if not os.path.exists(f'e/{pre}{a}.T'): continue
        X = np.loadtxt(f'e/{pre}{a}.T'); c = int(best(H[tu, 3] + X[tu, 1], H[tu, 4]) < best(H[tu, 3] + X[tu, 0], H[tu, 4])); o = [best(H[te, 3] + X[te, c], H[te, 4])]
        for n, t in (('J', J), ('N', N)): o.append(best(np.loadtxt(f'e/{n}.{net}') + np.loadtxt(f'e/{pre}{a}.{n}')[:, c], t))
        print('%-16s' % (net + ' ' + a), *['%8.2f' % (1e4 * x) for x in o], 'rm'[c])
