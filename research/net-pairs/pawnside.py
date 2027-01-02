"""pawnside.py labels OUT | table TURNOVER NAME:OUTPUT...: pairs of a pawn and a piece by kind, side and where the piece stands as the pawn goes: 1 square ahead on its file, 2 or more ahead, behind on it, beside on the rank,
on a diagonal ahead / behind, one file off ahead (not diagonal) / behind, elsewhere ahead (or level) / behind."""
import array, struct, sys
M = 768; K = 'PNBRQK'; W = ['ahead 1', 'ahead 2+', 'behind on file', 'rank', 'diag ahead', 'diag behind', 'next file ahead', 'next file behind', 'else ahead', 'else behind']
def lab(a, b):
    p, x = (a, b) if a % 384 < 64 else (b, a)
    if p % 384 >= 64 or x % 384 < 64: return 65535
    d = (x % 64 // 8 - p % 64 // 8) * (1 if p < 384 else -1); f = abs(x % 8 - p % 8)
    w = (0 if d == 1 else 1 if d > 1 else 2) if f == 0 else 3 if d == 0 else (4 if d > 0 else 5) if f == abs(d) else (6 if d > 0 else 7) if f == 1 else 8 if d > 0 else 9
    return ((int(p // 384 != x // 384)) * 5 + x % 384 // 64 - 1) * 10 + w
g = [lab(a, b) for a in range(M) for b in range(a + 1, M)]
if sys.argv[1] == 'labels': open(sys.argv[2], 'wb').write(array.array('H', [x for x in g for _ in range(3)]).tobytes()); sys.exit()
t = open(sys.argv[2], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:]); c, n = [0.0] * 100, [0] * 100
for q, x in enumerate(g):
    if x != 65535: c[x] += t[2 * q] / ev; n[x] += t[2 * q + 1] > 0
for r in sys.argv[3:]:
    nm, f = r.split(':'); L = open(f).read().splitlines(); base = [float(l.split()[1]) for l in L if l.startswith('all 0')][0]; v = {int(l.split('\t')[0]): [100 / base * float(x) for x in l.split('\t')[1:]] for l in L if '\t' in l}
    print('\n' + nm)
    for x in sorted(v, key=lambda x: -v[x][0])[:18]: print(f"  {'their' if x >= 50 else 'own'} {K[x // 10 % 5 + 1]} {W[x % 10]:17} {n[x]:5} rows {c[x]:5.2f} ch  left out {v[x][0]:+.3f} +-{1.96 * v[x][1]:.3f}  alone {v[x][2]:+.3f}  per change {v[x][0] / max(c[x], 1e-9):+.3f}")
