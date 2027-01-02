"""matched.py TURNOVER LIST OUT: a rival of equal price: for each chosen pair with its twin one that was not chosen, with the nearest number of changes an evaluation, each used once. Seed fixed."""
import array, bisect, random, struct, sys
M = 768; pid = lambda a, b: a * (2 * M - 1 - a) // 2 + b - a - 1; pair = [(a, b) for a in range(M) for b in range(a + 1, M)]; tw = lambda m: (m + 384) % 768 ^ 56
def twin(q): a, b = map(tw, pair[q]); return pid(a, b) if a < b else pid(b, a)
t = open(sys.argv[1], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:]); mine = {i // 3 for i in array.array('I', open(sys.argv[2], 'rb').read())}
pawn = lambda m: m % 384 < 64; c = lambda q, x: t[2 * q] + (t[2 * x] if x != q else 0); r = random.Random(4)
free = sorted((c(q, x), r.random(), q, x) for q in range(len(pair)) for x in [twin(q)] if q <= x and q not in mine and not (pawn(pair[q][0]) and pawn(pair[q][1])))
want = [(c(q, x), q) for q in mine for x in [twin(q)] if q <= x]; r.shuffle(want); nxt = list(range(len(free) + 1))
def find(i):   # the first place from i on that is not used
    while nxt[i] != i: nxt[i] = nxt[nxt[i]]; i = nxt[i]
    return i
out, cost = [], 0
for w, _ in want:
    i = find(bisect.bisect_left(free, (w, 0)))
    if i == len(free): i = find(0)
    if i == len(free): break
    k, _, q, x = free[i]; nxt[i] = i + 1; out += [3 * q] + ([3 * x] if x != q else []); cost += k
open(sys.argv[3], 'wb').write(array.array('I', sorted(out)).tobytes()); print(f'{len(out)} rows for {len(mine)}, changes {cost / ev:.2f} for {sum(k for k, _ in want) / ev:.2f}')
