"""choose.py SCORES TURNOVER IDS OUT BUDGET RULE [SEED]: a list of pairs without classes whose changes an evaluation (both sides added up) come to BUDGET.
SCORES: of `--ap-score`, for the rows IDS (`flat`: all pairs); TURNOVER: of turnover.py. Twins (colours swapped, board upside down) are taken or left together: gains and prices added.
RULE: price  by gain for each change; gain  by gain alone; often  most often active; calm  fewest changes for each active case, among those active at least once in 2,000 positions a side; random  by chance, weighted by how often they are active."""
import array, random, struct, sys
M = 768; pid = lambda a, b: a * (2 * M - 1 - a) // 2 + b - a - 1
pair = [(a, b) for a in range(M) for b in range(a + 1, M)]; tw = lambda m: (m + 384) % 768 ^ 56
def twin(q): a, b = map(tw, pair[q]); return pid(a, b) if a < b else pid(b, a)
v = array.array('d', open(sys.argv[1], 'rb').read()); pos = v[-1]
ids = range(0, 3 * len(pair), 3) if sys.argv[3] == 'flat' else array.array('I', open(sys.argv[3], 'rb').read())
full = len(v) - 1 == 9 * len(pair)   # the scores of a net with all 883,584 rows; those without classes use the first of three
t = open(sys.argv[2], 'rb').read(); ev, _ = struct.unpack('<QQ', t[:16]); t = array.array('I', t[16:])
n, g = [0.0] * len(pair), [0.0] * len(pair); have = bytearray(len(pair))
for k, i in enumerate(ids):
    q = i // 3; r = i if full else k; n[q], g[q] = v[3 * r] / pos, (v[3 * r + 1] + v[3 * r + 2]) / pos; have[q] = 1
# Changes an evaluation = active cases an evaluation x changes for each active case. Both from our searches, helped out where a pair is seldom met there: its activity in the
# training data counts as a million evaluations, and the whole kind of pair gives 50 active cases of the rate.
kind = lambda q: (pair[q][0] // 64, pair[q][1] // 64); ch, ac = {}, {}
for q in range(len(pair)): k = kind(q); ch[k] = ch.get(k, 0) + t[2 * q]; ac[k] = ac.get(k, 0) + t[2 * q + 1]
def price(q): k = kind(q); return (t[2 * q] + 50 * ch[k] / max(1, ac[k])) / (t[2 * q + 1] + 50) * (t[2 * q + 1] + 1e6 * n[q]) / (ev + 1e6)
c = [price(q) for q in range(len(pair))]
G = [(q, x) for q in range(len(pair)) if have[q] for x in [twin(q)] if q <= x and (q == x or have[x])]
both = lambda f, q, x: f[q] + (f[x] if x != q else 0)
rule, B, r = sys.argv[6], float(sys.argv[5]), random.Random(int(sys.argv[7]) if len(sys.argv) > 7 else 1)
key = {'price': lambda q, x: both(g, q, x) / both(c, q, x), 'gain': lambda q, x: both(g, q, x), 'often': lambda q, x: both(n, q, x),
       'calm': lambda q, x: both(n, q, x) / both(c, q, x) if both(n, q, x) > 1e-3 else 0, 'random': lambda q, x: r.random() ** (1 / max(both(n, q, x), 1e-12))}[rule]
pos_only = rule in ('price', 'gain'); G = sorted(((key(q, x), q, x) for q, x in G if both(n, q, x) > 0 and (not pos_only or both(g, q, x) > 0)), reverse=True)
out, cost, gain, act = [], 0, 0, 0
for k, q, x in G:
    p = both(c, q, x)
    if cost + p > B: continue
    cost += p; gain += both(g, q, x); act += both(n, q, x); out += [3 * q] + ([3 * x] if x != q else [])
    if cost > 0.999 * B: break
open(sys.argv[4], 'wb').write(array.array('I', sorted(out)).tobytes())
print(f'{rule} {B}: {len(out)} rows, {cost:.2f} changes an evaluation, {act / 2:.1f} active a side, sum of single gains {gain:.3e} of {sum(g):.3e}')
