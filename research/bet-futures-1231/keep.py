"""keep.py CHEAP MAIN: scale of the expected score (from game results), rows of the learning set to use (not in the main set, not in check, not over)."""
import sys
from lib import *
r, _ = load(sys.argv[1]); m, _ = load(sys.argv[2]); s = r['s'][:, 0]; ok = abs(s) < 20000
K = fit_scale(s[ok], r['res'][ok]); dup = np.isin(r['key'], m['key'])
keep = ok & ~dup & (r['check'] == 0) & (r['replies'] > 0)
np.savez(sys.argv[1] + '.keep.npz', keep=keep, K=K); print(f'{len(r)} rows, {keep.sum()} kept, {dup.sum()} also in the main set, scale {K}; main set {len(m)} rows, {len(np.unique(m["key"]))} different')
