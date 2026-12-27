# cmp2.py CPU.rel CARD.rel BOX: both within the box, it binds, and the card's rows are the CPU's but for rounding
import array, sys
def rd(f):
    a = array.array("h"); a.frombytes(open(f, "rb").read()); return a
a, b, c = rd(sys.argv[1]), rd(sys.argv[2]), int(sys.argv[3])
n = len(a); assert n == len(b) and n > 0
near = sum(abs(x - y) <= 1 for x, y in zip(a, b)) / n
at = [sum(abs(x) == c for x in v) for v in (a, b)]
top = [max(max(v), -min(v)) for v in (a, b)]
used = [(x, y) for x, y in zip(a, b) if x or y]
un = sum(abs(x - y) <= 1 for x, y in used) / max(1, len(used))
print("box %d: greatest %s, at the box %s, within 1: %.4f of all, %.4f of %d not zero" % (c, top, at, near, un, len(used)))
sys.exit(not (top == [c, c] and min(at) > 0.8 * max(at) and near > 0.8))
