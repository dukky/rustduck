"""pick.py SEL: for each kind:arm the weight with the least held-out score loss; prints 'kind:arm weight'"""
import sys, glob, numpy as np
best = {}
for f in glob.glob(sys.argv[1] + '/*.npz'):
    k, a, _, _, w = f.split('/')[-1][:-4].split(':'); v = float(np.load(f)['best'][0]); best[k + ':' + a] = min(best.get(k + ':' + a, (9, 0)), (v, w))
for k, (v, w) in sorted(best.items()): print(k, w)
