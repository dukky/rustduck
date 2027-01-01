"""outside.py NET...: the nets against two outside engines (judging only): m0 = 10,000 quiet game positions, m2 = 31,446 places in the search trees of 500 openings, each with the real bound; quiet there = quiescence does not raise the value.
Per cent less than the shipped net (then than the second net); squared error in expected score after the best scale, cost of the wrong side of the bound; 95% by opening (m0: by position)."""
import gzip, os, sys; import numpy as np
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); N = ['ship'] + sys.argv[1:]; L = lambda f: np.fromfile(f, np.float32).astype(float); r = np.random.default_rng(3)
def scale(v, y): K = np.linspace(.001, .006, 501); e = [((sg(v * k) - y) ** 2).mean() for k in K]; return K[int(np.argmin(e))]
def cmp(x, y, g):
    n = g.max() + 1; W = r.multinomial(n, np.ones(n) / n, 1000) if n < 5000 else r.poisson(1, (400, n)); p = np.bincount(g, x, n); q = np.bincount(g, y, n); return '%+.1f [%+.1f, %+.1f]%%' % (100 * (1 - p.sum() / q.sum()), *np.percentile(100 * (1 - (W @ p) / (W @ q)), [2.5, 97.5]))
R = [l.split('\t') for l in gzip.open('vc/m0-sample.tsv.gz', 'rt')]; y0 = np.array([float(x[0]) for x in R]); g0 = np.arange(len(R))
F = [l.strip() for l in open('vc/nodefens.txt')]; ix = {f: i for i, f in enumerate(F)}; q = np.array([l.split()[1:3] for l in open('vc/lab.5000')], float); M = [l.rstrip('\n').split('\t') for l in gzip.open('vc/m2-sample.tsv.gz', 'rt')]; M = [m for m in M if m[4] in ix]
i = np.array([ix[m[4]] for m in M]); op = np.unique([m[0] for m in M], return_inverse=True)[1]; B = np.array([float(m[2]) for m in M]); y = np.array([float(m[3]) for m in M]); quiet = abs(q[i, 1] - q[i, 0]) < 8; print(len(M), 'tree places,', quiet.sum(), 'quiet')
E = {}
for n in N:
    v0, v = L(f'm0.{n}.f32'), L(f'm2.{n}.f32')[i]; e = [(sg(v0 * scale(v0, y0)) - y0) ** 2]
    for w in (quiet, ~quiet): a = sg(v[w] * scale(v[w], y[w])); e += [(a - y[w]) ** 2, abs(y[w] - B[w]) * ((a >= B[w]) != (y[w] >= B[w]))]
    E[n] = e
T = ['game positions, error', 'quiet tree, error', 'quiet tree, wrong side', 'other tree, error', 'other tree, wrong side']; G = [g0, op[quiet], op[quiet], op[~quiet], op[~quiet]]
for z in os.environ.get('POOL', '').split():
    x, y_ = [[np.mean([E[k][j] for k in side.split('+')], 0) for j in range(5)] for side in z.split('/')]; print(f'pooled {z}: ' + '; '.join(f'{t} {cmp(a, b, g)}' for t, a, b, g in zip(T, x, y_, G)))
for b in N[:1]:
    for n in N[1:]:
        if n != b: print(f'{n} against {b}: ' + '; '.join(f'{t} {cmp(x, z, g)}' for t, x, z, g in zip(T, E[n], E[b], G)))
