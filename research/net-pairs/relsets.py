"""relsets.py make DIR | table TURNOVER TIME-PER-ROW OUTPUT [OUTPUT-256]: sets of attack relations: labels (own or enemy attacker, its kind, own or enemy victim, its kind) and the sets made of them."""
import array, struct, sys
M = 768; K = 'PNBRQK'
def reach(a):
    c, k, x, y = a // 384, a % 384 // 64, a % 8, a % 64 // 8; o = []
    for v in range(64):
        X, Y = abs(v % 8 - x), abs(v // 8 - y)
        if [X == 1 and v // 8 - y == (1 if c == 0 else -1) and 0 < y < 7, X * Y == 2, X == Y > 0, (X == 0) != (Y == 0), X == Y > 0 or (X == 0) != (Y == 0), max(X, Y) == 1][k]: o.append(v)
    return o
rel = [(a // 64, cv * 6 + kv) for a in range(M) for v in reach(a) for cv in (0, 1) for kv in range(5)]; assert len(rel) == 75040
lab = lambda a, v: (a // 6 * 6 + a % 6) * 10 + v // 6 * 5 + v % 6      # a, v: 0..11
L = [lab(a, v) for a, v in rel]; full = [(ca, ka, cv, kv) for ca in (0, 1) for ka in range(6) for cv in (0, 1) for kv in range(5)]
S = [('ALL relations', lambda *z: True), ('sliders attack', lambda ca, ka, cv, kv: ka in (2, 3, 4)), ('steppers attack', lambda ca, ka, cv, kv: ka not in (2, 3, 4)), ('defence', lambda ca, ka, cv, kv: ca == cv), ('attack', lambda ca, ka, cv, kv: ca != cv),
     ('own defends own', lambda ca, ka, cv, kv: ca == cv == 0), ('enemy defends enemy', lambda ca, ka, cv, kv: ca == cv == 1), ('own attacks enemy', lambda ca, ka, cv, kv: ca < cv), ('enemy attacks own', lambda ca, ka, cv, kv: ca > cv)]
S += [(f'by {K[k]}', lambda ca, ka, cv, kv, k=k: ka == k) for k in range(6)] + [(f'of {K[k]}', lambda ca, ka, cv, kv, k=k: kv == k) for k in range(5)]
S += [(f"{K[i]} {'defends' if d else 'attacks'} {K[j]}", lambda ca, ka, cv, kv, i=i, j=j, d=d: ka == i and kv == j and (ca == cv) == d) for d in (False, True) for i in range(6) for j in range(5)]
S += [('sliders defend', lambda ca, ka, cv, kv: ka in (2, 3, 4) and ca == cv), ('sliders defend pawns', lambda ca, ka, cv, kv: ka in (2, 3, 4) and ca == cv and kv == 0), ('sliders defend pieces', lambda ca, ka, cv, kv: ka in (2, 3, 4) and ca == cv and kv > 0),
      ('queen and king defend', lambda ca, ka, cv, kv: ka > 3 and ca == cv), ('queen defends', lambda ca, ka, cv, kv: ka == 4 and ca == cv), ('king defends', lambda ca, ka, cv, kv: ka == 5 and ca == cv)]
sets = [(n, [i for i, z in enumerate(full) if f(*z)]) for n, f in S]
if sys.argv[1] == 'make':
    open(sys.argv[2] + '/rel.labels', 'wb').write(array.array('H', L).tobytes()); open(sys.argv[2] + '/rel.sets', 'w').write(''.join(f"{n}\t{' '.join(map(str, v))}\n" for n, v in sets)); print(len(sets), 'sets'); sys.exit()
t = open(sys.argv[2], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:])[768 * 767:]; c = [0.0] * 120; act = [0.0] * 120
for i, l in enumerate(L): c[l] += t[2 * i] / ev; act[l] += t[2 * i + 1] / ev
per = float(sys.argv[3]); R = [{x.split('\t')[0]: [float(y) for y in x.split('\t')[1:]] for x in open(f) if '\t' in x} for f in sys.argv[4:]]
row = {n: (sum(c[i] for i in v), sum(act[i] for i in v)) for n, v in sets}
print(f"{'set':24} changes  time   loss when off" + '   at 256' * (len(R) > 1) + '    for each changed row')
for n, v in sorted(sets, key=lambda x: R[0][x[0]][0] / max(row[x[0]][0], 1e-9)):
    if row[n][0] > 0.02: print(f'{n:24} {row[n][0]:6.2f} {per * row[n][0]:5.1f}%  {R[0][n][0]:6.2f} +-{R[0][n][1]:.2f}' + (f'  {R[1][n][0]:6.2f}' if len(R) > 1 else '') + f'  {R[0][n][0] / row[n][0]:7.3f}')
