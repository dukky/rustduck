"""judge.py DIR CAP PART PARTS [MINP]: the two outside engines on a random sample (up to CAP a stream) of distinct flagged mistakes in DIR/* -> DIR.j.PART; for confirmed ones also F's move at 250,000 nodes and its loss."""
import sys, json, glob, os, zlib
from common import *; from distinct import load
d, cap, a, n = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]); minp = float(sys.argv[5]) if len(sys.argv) > 5 else 0
sc = lambda v: (sg(v[0] / 82) + sg(v[1] / 88)) / 2; p, o, f = E('p', 16), E('o', 16), E('f', 32); out = f'{d}.j.{a}'
done = {(r['f'], r['i']) for r in map(json.loads, open(out))} if os.path.exists(out) else set()
with open(out, 'a', buffering=1) as h:
    J = []
    for fl in sorted(glob.glob(d + '/*')):
        k = [(zlib.crc32(f"{fl}{r['i']}".encode()), r['i'], r) for r in load(fl)[0] if r.get('dist') and r['p'] >= minp]; k.sort(key=lambda x: x[:2]); J += [(q[0], os.path.basename(fl), q[1], q[2]) for q in k[:cap]]
    J.sort(key=lambda x: x[:3])
    for c, fl, i, r in J:
        if c % n != a or (fl, i) in done: continue
        T = lambda m: sc([p.go(r['fen'], 200000, m)[0], o.go(r['fen'], 200000, m)[0]])
        x, y = T(r['m']), T(r['b']); q = {'f': fl, 'i': i, 'jm': round(x, 4), 'jb': round(y, 4), 'l': round(y - x, 4)}
        if y - x >= .05:
            m = f.go(r['fen'], 250000)[1]; q['m250'] = m; q['l250'] = round(max(x, y) - (x if m == r['m'] else y if m == r['b'] else T(m)), 4)
        h.write(json.dumps(q) + '\n')
