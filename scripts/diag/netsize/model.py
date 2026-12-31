#!/usr/bin/env python3
"""Elo against size, from measured time a node and our matches: model.py [cost factor] [value factor]

Unknowns are drawn from the ranges written here, then weighted by how well they foretell the three matches of
1,024 against 1,536 columns with relations (tests 200, 201+204, 205). Costs: TIME below, measured (window.sh).
The two factors ask what if: width costs that part of its time, or is worth that many times its value.
"""
import math
import random
import sys

CF, VF = (float(x) for x in (sys.argv[1:] + ["1", "1"])[:2])
TC = ("10+0.1", "60+0.6", "120+1", "10+0.1 x8", "120+1 x8")  # x8: eight threads
W = [512, 640, 768, 896, 1024, 1152, 1280, 1536, 2048]
# time a node against 1,024 columns, one engine a core; set from the results
TIME = {512: 0.856, 768: 0.918, 1024: 1.0, 1280: 1.077, 1536: 1.159, 2048: 1.305}
random.seed(1)
N = 40000


def log_time(w):
    k = sorted(TIME)
    a = max(x for x in k if x <= w)
    b = min(x for x in k if x >= w)
    f = 0 if a == b else (w - a) / (b - a)
    return (1 - f) * math.log2(TIME[a]) + f * math.log2(TIME[b])


def phi(x, s):
    return math.exp(-x * x / 2 / s / s)


rows = []
for _ in range(N):
    s = random.gauss(15, 15)  # a doubling, 1/10 scale, mean of 1,024 to 1,536: loss gap says 8 to 25, matches without relations 56 to 75
    r = math.exp(random.gauss(math.log(1.8), 0.45))  # how much more a doubling is worth one doubling further down; our losses without relations say 1.5, but below 768 the relations fill all columns
    c = random.gauss(1, 0.15)  # our time ratios against those of the machines that played
    k = {"10+0.1": random.gauss(76, 8), "60+0.6": random.gauss(55, 10), "120+1": random.gauss(48, 10), "10+0.1 x8": random.gauss(60, 10), "120+1 x8": random.gauss(42, 10)}
    v = {"10+0.1": 1.0, "60+0.6": random.gauss(0.85, 0.1), "120+1": random.gauss(0.8, 0.1), "10+0.1 x8": random.gauss(0.9, 0.1), "120+1 x8": random.gauss(0.75, 0.1)}
    seed = random.gauss(0, 2.5)  # of the pair of nets, the same in all three matches
    odd = random.gauss(0, 6)  # what a smooth curve through one pair of widths cannot know, for each doubling away from 1,024
    full = math.exp(random.gauss(math.log(1.1), 0.15))  # full training against 1/10
    base = s * math.log(r) / (1 - r**-0.585) * 0.585 if abs(math.log(r)) > 1e-3 else s
    gain = lambda w: base * (1 - r ** -math.log2(w / 1024)) / math.log(r) if abs(math.log(r)) > 1e-3 else base * math.log2(w / 1024)
    g, t = gain(1536) + seed, log_time(1536) * c
    p = phi(g - 7.6, 3.0) * phi(g - k["10+0.1"] * t + 16.8, 3.0) * phi(g * v["60+0.6"] - k["60+0.6"] * t + 15.0, 3.4)
    rows.append((p, {(tc, w): full * VF * v[tc] * gain(w) + odd * math.log2(w / 1024) - k[tc] * CF * c * log_time(w) for tc in k for w in W}, {w: full * gain(w) + odd * math.log2(w / 1024) for w in W}))
total = sum(p for p, _, _ in rows)


def stats(f):
    x = sorted((f(e, g), p) for p, e, g in rows)
    out, a = [], 0
    want = [0.025, 0.5, 0.975]
    for v, p in x:
        a += p / total
        while want and a >= want[0]:
            out.append(v)
            want.pop(0)
    return out


def show(q):
    return "%+5.1f [%+.0f, %+.0f]" % (q[1], q[0], q[2])


print("columns | time | equal nodes, full nets | " + " | ".join(TC))
for w in W:
    print(w, "| %+.0f%%" % (100 * (2 ** log_time(w) - 1)), "|", show(stats(lambda e, g: g[w])), "|", " | ".join(show(stats(lambda e, g, tc=tc: e[tc, w])) for tc in TC))
for tc in TC:
    best, left = {}, []
    for p, e, _ in rows:
        w = max(W, key=lambda w: e[tc, w])
        best[w] = best.get(w, 0) + p / total
        left.append((e[tc, w], p))
    mean = {w: sum(p * e[tc, w] for p, e, _ in rows) / total for w in W}
    print(tc, "best size:", ", ".join("%d %.0f%%" % (w, 100 * best.get(w, 0)) for w in W), "| left on the table if we knew: %.1f" % (sum(x * p for x, p in left) / total), "| best single choice %d, %+.1f" % (max(mean, key=mean.get), max(mean.values())))
print("768: truly above 0 at 10+0.1 %.0f%%, above +6 %.0f%%; 60+0.6 %.0f%%, 120+1 %.0f%%" % tuple(100 * sum(p for p, e, _ in rows if e[tc, 768] > b) / total for tc, b in (("10+0.1", 0), ("10+0.1", 6), ("60+0.6", 0), ("120+1", 0))))
