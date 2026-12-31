#!/usr/bin/env python3
"""read.py raw.jsonl: time a node by shape, against the mean of the engines of today's size in the same round (two copies in the main group)."""
import json
import math
import statistics as st
import sys

for line in open(sys.argv[1]):
    d = json.loads(line)
    arms, res = d["arms"], [x for _, x in d["res"]]
    rate = [[math.log(t / n) for n, t in x] for x in res]
    base = [i for i, a in enumerate(arms) if a == "copy" or i == 0]
    print("== cores", d["args"][3], "depth", d["args"][2], "rounds", len(res))
    for i, a in enumerate(arms):
        ref = [b for b in base if b != i or len(base) == 1]
        v = [r[i] - st.mean(r[b] for b in (ref if i in base else base)) for r in rate]
        e = 196 * st.stdev(v) / len(v) ** 0.5 if len(v) > 1 else 0
        print("%-7s %+6.1f%% +-%.1f   %.0fk nodes/s" % (a, 100 * (math.exp(st.mean(v)) - 1), e, st.median(n / t for n, t in (x[i] for x in res))))
