"""nonzero.py CPU.rel CARD.rel: the rows behind the relations', trained by both for 24 steps at a high rate with values of at most 20. Of the values that are not zero in both nets, how many lie within 1, and how many
have the same sign: so that the many zeros cannot hide a fault (a weakness of the other comparison, found in the review of pairs-files)."""
import array, sys
def rows(p):
    a = array.array("h"); a.frombytes(open(p, "rb").read()); return a[75040 * 512:]
a, b = rows(sys.argv[1]), rows(sys.argv[2]); assert len(a) == len(b) == 1370 * 512; bad = False
for name, lo, hi in (("pairs", 0, 906), ("files", 906, 978), ("pieces", 978, 1370)):
    v = [(x, y) for x, y in zip(a[lo * 512:hi * 512], b[lo * 512:hi * 512]) if x or y]
    near, sign = sum(abs(x - y) <= 1 for x, y in v) / len(v), sum((x > 0) == (y > 0) and (x < 0) == (y < 0) for x, y in v) / len(v)
    print(f"NONZERO {name}: {len(v)} values, within 1: {near:.3f}, same sign: {sign:.3f}"); bad |= sign < 0.9
sys.exit(bad)
