"""score.py A B [PGN...]: Elo of A against B over all their PGNs in g/, 95% by opening pair (pentanomial)."""
import glob, math, re, sys
A, B = sys.argv[1:3]; R = {}; s = []
for f in sys.argv[3:] or sorted(glob.glob(f'g/{A}-{B}-[0-9]*.pgn')):
    for i, g in enumerate(re.split(r'\n(?=\[Event )', open(f).read())):
        w, r, o = (re.search(r'\[%s "([^"]*)"' % k, g) for k in ('White', 'Result', 'Round'))
        if not (w and r) or r[1] == '*': continue
        x = {'1-0': 1, '0-1': 0}.get(r[1], .5); R.setdefault((f, o[1].split('.')[0]), []).append(x if w[1] == A else 1 - x)
p = [sum(v) / 2 for v in R.values() if len(v) == 2]; n = len(p); m = sum(p) / n; sd = (sum((x - m) ** 2 for x in p) / (n - 1)) ** .5; e = lambda x: -400 * math.log10(1 / x - 1); h = 1.96 * sd / n ** .5
print(f'{A} against {B}: {e(m):+.1f} [{e(m - h):+.1f}, {e(m + h):+.1f}], {2 * n} games')
