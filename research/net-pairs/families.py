"""families.py TURNOVER LIST...: what a list holds: by kind of pair and by what the pair is (labels of ours: attack = one could take or guard the other on an open board; line = on one line,
no such attack; near = no line, 2 or fewer files and ranks apart; far)."""
import array, collections, struct, sys
M = 768; K = 'PNBRQK'; pair = [(a, b) for a in range(M) for b in range(a + 1, M)]
t = open(sys.argv[1], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:])
def reach(m, s):
    k, c = m % 384 // 64, m // 384; x, y = s % 8 - m % 8, s % 64 // 8 - m % 64 // 8; X, Y = abs(x), abs(y)
    return [X == 1 and y == (1 if c == 0 else -1), X * Y == 2, X == Y, X * Y == 0, X == Y or X * Y == 0, max(X, Y) == 1][k]
def label(a, b):
    x, y = abs(a % 8 - b % 8), abs(a % 64 // 8 - b % 64 // 8)
    return 'attack' if reach(a, b) or reach(b, a) else 'line' if x == y or x * y == 0 else 'near' if max(x, y) <= 2 else 'far'
for f in sys.argv[2:]:
    q = [i // 3 for i in array.array('I', open(f, 'rb').read())]; c = [t[2 * x] / ev for x in q]; C = sum(c); s = 0; cut = {}
    for n, x in enumerate(sorted(c, reverse=True)):
        s += x
        for g in (.5, .9, .99):
            if s >= g * C and g not in cut: cut[g] = n + 1
    print(f'{f}: {len(q)} rows, {C:.2f} changes; half of them in {cut[.5]} rows, 90% in {cut[.9]}, 99% in {cut[.99]}')
    for name, key in (('kinds', lambda a, b: ' '.join(sorted((('own ' if m < 384 else 'their ') + K[m % 384 // 64] for m in (a, b))))), ('what', label)):
        n, h = collections.Counter(), collections.Counter()
        for x, y in zip(q, c): k = key(*pair[x]); n[k] += 1; h[k] += y
        print('  ', name, '; '.join(f'{k} {n[k]} rows {100 * z / C:.0f}%' for k, z in h.most_common(12)))
