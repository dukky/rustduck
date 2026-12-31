#!/usr/bin/env python3
"""ckptcmp.py A B: two trainers' runs A-8.log, A-1.log, A-1.ck against B's (widths.sh). Exit 1 if they disagree.

The checkpoint after one batch holds Adam's first moments, 0.1 x the mean gradient, so every layer's gradient can be compared.
Losses after 8 batches: at most 2e-5 apart; a layer's gradient: root mean square of the difference at most 1% of the gradient's.
"""
import array, math, re, struct, sys

H1, H2, INPUTS = 16, 32, 768
LOSS, GRAD = 2e-5, 0.01


def losses(path):
    m = re.findall(r"train ([0-9.]+) val ([0-9.]+) \(quantized ([0-9.]+)", open(path).read())
    return [float(x) for x in m[-1]]


def layers(path):
    raw = open(path, "rb").read()
    h, w1, step, _ = struct.unpack("<4Q", raw[8:40])
    f = array.array("f", raw[40:])
    assert step == 1 and len(f) % 3 == 0, (step, len(f))
    p, m = f[: len(f) // 3], f[len(f) // 3 : 2 * len(f) // 3]
    b, hd = w1 & 0xFFFFFFFF, w1 >> 56
    nin = h if hd >= 2 else 2 * h
    small = [("b1", H1), ("W2", H1 * H2), ("b2", H2), ("W3", H2), ("b3", 1)]
    rest = h + 2 * h * b + b + b * (H1 * nin + sum(n for _, n in small))
    ft = len(p) - rest
    assert ft % (INPUTS * h) == 0, "this comparison is for nets without a factoriser or relations"
    out, at = {}, 0
    for name, n in [("inputs", ft), ("inputs bias", h), ("out", 2 * h * b), ("out bias", b)]:
        out[name] = (p[at : at + n], m[at : at + n]); at += n
    each, start, at = (len(p) - at) // b, at, 0
    for name, n in [("W1", H1 * nin)] + small:
        out[name] = tuple([v for k in range(b) for v in x[start + k * each + at : start + k * each + at + n]] for x in (p, m)); at += n
    return out


a, b = sys.argv[1:3]
bad = []
la, lb = losses(a + "-8.log"), losses(b + "-8.log")
if max(abs(x - y) for x, y in zip(la, lb)) > LOSS:
    bad.append("losses")
print(f"== {a} | {b}\n  8 batches, train / val / rounded: {la} | {lb}")
ga, gb = layers(a + "-1.ck"), layers(b + "-1.ck")
for name, (pa, ma) in ga.items():
    pb, mb = gb[name]
    size, diff = (math.sqrt(sum(x * x for x in d) / len(d)) for d in (ma, [x - y for x, y in zip(ma, mb)]))
    rel = diff / size if size else (0.0 if diff == 0 else math.inf)
    if not rel <= GRAD:
        bad.append(name)
    print(f"  {name:12} gradient {size * 10:.3e}, difference {rel:9.2e} of it, weights after the step at most {max(abs(x - y) for x, y in zip(pa, pb)):.1e} apart")
print("  DIFFERENT: " + ", ".join(bad) if bad else "  EQUAL")
sys.exit(bool(bad))
