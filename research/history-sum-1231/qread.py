"""qread.py OUT NAMES...: gain a move against main, hundredths of a point, 95% by game; Elo at 7.7 for 0.01."""
import sys, glob, collections, numpy as np
G = collections.defaultdict(list)
for f in glob.glob(sys.argv[1] + '.?'):
    for l in open(f): w = l.split(); G[int(w[0])].append([float(x) for x in w[2:]])
S = np.array([np.sum(v, 0) for v in G.values()]); n = np.array([len(v) for v in G.values()]); R = np.random.default_rng(1).integers(0, len(n), (4000, len(n))); print(len(n), 'games', n.sum(), 'positions')
b = S[R].sum(1) / n[R].sum(1)[:, None]; m = S.sum(0) / n.sum(); D = np.concatenate([np.array(v) for v in G.values()])
for k, c in enumerate(sys.argv[2:]):
    lo, hi = np.percentile(b[:, k], [2.5, 97.5]); print(f'{c:10s} {m[k]:+.3f} [{lo:+.3f}, {hi:+.3f}]  Elo {770 * m[k]:+.0f} [{770 * lo:+.0f}, {770 * hi:+.0f}]  valued differently {100 * np.mean(D[:, k] != 0):.0f}%')
