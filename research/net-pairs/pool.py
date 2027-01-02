"""pool.py, on the server: one pool of attack relations and pairs of men (docs/net-pairs-2027-01-01.md, section 5). Ids: a pair without classes 3 x number, a relation 883,584 + its row.
  pool.py prep TURNOVER              lists/pool.ids, lists/rel.ids, pool-price.bin; prints the budget: what all relations change an evaluation
  pool.py calm TURNOVER              lists/pool-calm.ids: the units that change least, up to the budget
  pool.py learn TURNOVER LAMBDA...   group lasso from the net without relations; of the runs that leave the budget or more the nearest one, cut to it; lists/pool-learned.ids
A unit is a fact and its twin (colours swapped, board upside down): taken or left together. The price: changes an evaluation in our own search."""
import array, os, re, struct, subprocess, sys
T, M, IDS = os.path.expanduser(os.environ.get('TR', './nnue-trainer6')), 768, 883584; P = IDS // 3; pid = lambda a, b: a * (2 * M - 1 - a) // 2 + b - a - 1
pair = [(a, b) for a in range(M) for b in range(a + 1, M)]; tw = lambda m: (m + 384) % 768 ^ 56; pawn = lambda m: m % 384 < 64
def reach(a):   # as the trainer's numbering: where a man of this kind can hit on an empty board, a pawn only from ranks 2 to 7
    c, k, x, y = a // 384, a % 384 // 64, a % 8, a % 64 // 8; o = []
    for v in range(64):
        X, Y = abs(v % 8 - x), abs(v // 8 - y)
        if [X == 1 and v // 8 - y == (1 if c == 0 else -1) and 0 < y < 7, X * Y == 2, X == Y > 0, (X == 0) != (Y == 0), X == Y > 0 or (X == 0) != (Y == 0), max(X, Y) == 1][k]: o.append(v)
    return o
rel = [(a, cv * 384 + kv * 64 + v) for a in range(M) for v in reach(a) for cv in (0, 1) for kv in range(5)]; R = {x: i for i, x in enumerate(rel)}; assert len(rel) == 75040
# a fact is a number 0..P (pairs), P.. (relations)
def twin(q):
    if q >= P: a, v = rel[q - P]; return P + R[tw(a), tw(v)]
    a, b = map(tw, pair[q]); return pid(a, b) if a < b else pid(b, a)
name = lambda q: 3 * q if q < P else IDS + q - P
t = open(sys.argv[2], 'rb').read(); ev = struct.unpack('<Q', t[:8])[0]; t = array.array('I', t[16:]); N = P + 75040; assert len(t) == 2 * N
kind = [(0, a // 64, b // 64) for a, b in pair] + [(1, a // 64, v // 64) for a, v in rel]; ch, ac = {}, {}
for q in range(N): ch[kind[q]] = ch.get(kind[q], 0) + t[2 * q]; ac[kind[q]] = ac.get(kind[q], 0) + t[2 * q + 1]
# Seldom met in our searches: the rate of changes for each active case is helped out by 50 cases of its kind.
c = [(t[2 * q] + 50 * ch[kind[q]] / max(1, ac[kind[q]])) / (t[2 * q + 1] + 50) * (t[2 * q + 1] + .5) / ev for q in range(N)]
ok = lambda q: q >= P or not (pawn(pair[q][0]) and pawn(pair[q][1]))   # pawn with pawn: a pair has its own table, a relation stays
units = [(q, x) for q in range(N) if ok(q) for x in [twin(q)] if q <= x]; cost = lambda u: sum(c[q] for q in set(u))
BUDGET = sum(c[P:])
def save(f, us): ids = array.array('I', sorted(name(q) for u in us for q in set(u))); open(f, 'wb').write(ids.tobytes()); return len(ids)
def share(us):
    a, b = (sum(c[q] for u in us for q in set(u) if (q >= P) == r) for r in (True, False)); n, m = (sum((q >= P) == r for u in us for q in set(u)) for r in (True, False))
    return f'{a + b:.2f} changes an evaluation: relations {a:.2f} ({a / max(a + b, 1e-9):.0%}, {n} rows), pairs {b:.2f} ({b / max(a + b, 1e-9):.0%}, {m} rows)'
if sys.argv[1] == 'prep':
    os.makedirs('lists', exist_ok=True); save('lists/pool.ids', units); save('lists/rel.ids', [u for u in units if u[0] >= P]); o = array.array('f', [0.0]) * (IDS + 75040)
    for u in units:
        for q in set(u): o[name(q)] = max(cost(u) / len(set(u)), 1e-5)
    open('pool-price.bin', 'wb').write(o.tobytes()); print(f'budget {BUDGET:.2f}; the whole pool: {share(units)}')
if sys.argv[1] == 'calm':
    got, s = [], 0
    for u in sorted(units, key=cost):
        if s + cost(u) > BUDGET: break
        s += cost(u); got.append(u)
    save('lists/pool-calm.ids', got); print('calm:', share(got))
if sys.argv[1] == 'learn':
    S = ['--buckets', '8', '--king-buckets', 'kb8m', '--head', 'pairwise-skip', '--lambda', '0.5', '--threads', os.environ.get('T', '4'), '--rel', 'full', '--rel-width', '128', '--rel-clip', '127', '--pawn-pairs', 'near', '--pair-cols', '16', '--hot', 'files', '--hot-side', 'right',
         '--ap', '64', '--ap-at', '0', '--ap-rel', '--ap-mute-rel', '--ap-flat', '--ap-list', 'lists/pool.ids']
    EM = os.environ.get('EM', '100')  # millions of positions; less only to try the script
    at = {x: i for i, x in enumerate(array.array('I', open('lists/pool.ids', 'rb').read()))}; best = None
    for lam in sys.argv[3:]:
        n = f'nets/pool-{lam}-{EM}'
        if not os.path.exists(n + '.e1.bin.ap'):
            r = subprocess.run([T, 'train', '--data', 'data/train8', '--stream-stride', '8', '--out', n + '.bin', '--hidden', '256', '--factorise', '--mirror', '--epochs', '1', '--epoch-size', EM + '000000', '--lr', '1e-3', '--lr-end', '1e-5', '--wdl-skip', '4', '--seed', '12',
                '--shuffle-buffer', '8388608', '--ft-clip', '0.498039', '--checkpoint', '/dev/null', '--init', f'nets/base+norel+s8-s2-h256-{EM}.e1.bin', *S, '--ap-price', 'pool-price.bin', '--ap-lambda', lam], capture_output=True, text=True)
            open(n + '.log', 'w').write(r.stdout + r.stderr)
            if r.returncode: sys.exit(f'FAILED {lam} {r.stderr[-300:]}')
        w = array.array('b', open(n + '.e1.bin.ap', 'rb').read()); assert len(w) == 128 * len(at); sq = lambda q: sum(x * x for x in w[128 * at[name(q)]:128 * at[name(q)] + 128])
        live = [(u, z) for u in units for z in [[sq(q) for q in dict.fromkeys(u)]] if any(z)]; total = sum(cost(u) for u, _ in live); print(f'lambda {lam}:', share([u for u, _ in live]), flush=True)
        if total >= BUDGET and (best is None or total < best[0]): best = (total, lam, live)
    if best is None: sys.exit('FAILED: no run leaves the budget; a smaller lambda is needed')
    # Cut: most squared weight x active cases for each change first.
    got, s = [], 0
    for u, z in sorted(best[2], key=lambda e: -sum(y * (t[2 * q + 1] + .5) for q, y in zip(dict.fromkeys(e[0]), e[1])) / max(cost(e[0]), 1e-9)):
        if s + cost(u) <= BUDGET: s += cost(u); got.append(u)
    save('lists/pool-learned.ids', got); print(f'learned, from lambda {best[1]}:', share(got))
