"""ntdread.py OUT: nodes to depth 13 against main, mean log ratio over positions, 95% by game; and ratio of sums."""
import sys, glob, collections, numpy as np
D = collections.defaultdict(dict)
for f in glob.glob(sys.argv[1] + '.?'):
    for l in open(f): i, c, *n = l.split(); D[c][int(i)] = np.log(np.array(n, float))
for c in D:
    k = sorted(set(D['main']) & set(D[c])); x = np.array([(D[c][i] - D['main'][i]).mean() for i in k]); m = x.mean(); s = 1.96 * x.std(ddof=1) / len(x) ** .5
    e = lambda v: 100 * (np.exp(v) - 1); r = sum(np.exp(D[c][i]).sum() for i in k) / sum(np.exp(D['main'][i]).sum() for i in k)
    print(f'{c:12s} {len(k)} games  {e(m):+5.2f}% [{e(m - s):+.2f}, {e(m + s):+.2f}]   sums {100 * r - 100:+.2f}%')
