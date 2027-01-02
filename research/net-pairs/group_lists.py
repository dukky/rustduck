"""group_lists.py TURNOVER: lists/g-*.ids, groups to be trained alone, and lists/r-*.ids, for each a rival of as many changes an evaluation: whole groups (the same two kinds and the same step between them,
with their twins) drawn by chance from all others, so that the rows of a rival share their group rows as those of the group do. Seeds fixed.
  front1  a piece (any kind, either side) on the square straight ahead of a pawn
  front   the same, or further ahead on the pawn's file
  minor   an enemy knight or bishop on one line with a pawn (file, rank or diagonal)"""
import array, os, random, struct, sys
M = 768; pid = lambda a, b: a * (2 * M - 1 - a) // 2 + b - a - 1; pair = [(a, b) for a in range(M) for b in range(a + 1, M)]; tw = lambda m: (m + 384) % 768 ^ 56; pawn = lambda m: m % 384 < 64
def twin(q): a, b = map(tw, pair[q]); return pid(a, b) if a < b else pid(b, a)
def see(q):
    a, b = pair[q]; p, x = (a, b) if pawn(a) else (b, a)
    if not pawn(p) or pawn(x): return None
    return (x % 64 // 8 - p % 64 // 8) * (1 if p < 384 else -1), abs(x % 8 - p % 8), p // 384 != x // 384, x % 384 // 64
def front1(q): s = see(q); return s and s[1] == 0 and s[0] == 1
def front(q): s = see(q); return s and s[1] == 0 and s[0] > 0
def minor(q): s = see(q); return s and s[2] and s[3] in (1, 2) and (s[1] * s[0] == 0 or s[1] == abs(s[0]))
t = open(sys.argv[1], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:]); c = lambda u: sum(t[2 * q] for q in set(u)) / ev; act = lambda u: sum(t[2 * q + 1] for q in set(u)) / ev
# pawns stand on ranks 2 to 7 only
real = lambda q: all(not pawn(m) or 0 < m % 64 // 8 < 7 for m in pair[q]); U = [(q, x) for q in range(len(pair)) if real(q) and not all(map(pawn, pair[q])) for x in [twin(q)] if q <= x]
step = lambda q: (pair[q][0] // 64, pair[q][1] // 64, pair[q][1] % 8 - pair[q][0] % 8, pair[q][1] % 64 // 8 - pair[q][0] % 64 // 8)
os.makedirs('lists', exist_ok=True)
def save(f, us): ids = array.array('I', sorted(3 * q for u in us for q in set(u))); open(f'lists/{f}.ids', 'wb').write(ids.tobytes()); print(f'{f:10} {len(ids):6} rows {sum(map(c, us)):6.3f} changes {sum(map(act, us)) / 2:6.2f} active a side')
for i, (n, f) in enumerate((('front1', front1), ('front', front), ('minor', minor))):
    g = [u for u in U if f(u[0])]; assert all(bool(f(u[0])) == bool(f(u[1])) for u in U); save('g-' + n, g); B = sum(map(c, g)); r = random.Random(100 + i); w = {}
    for u in U:
        if not f(u[0]): w.setdefault(min(step(q) for q in u), []).append(u)
    o = sorted(w); r.shuffle(o); s, got, k = 0, [], 0
    for x in o:
        z = sum(map(c, w[x]))
        if z > 0 and s + z <= 1.01 * B: s += z; got += w[x]; k += 1
        if s > .99 * B: break
    print(f'{k} groups of', len(o), end=': ')
    save('r-' + n, got)
