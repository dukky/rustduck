#!/usr/bin/env python3
"""Reads files of `pairbench` (src/pairbench.rs): time against the first list, in % of its time a node, with 95% ranges.

  pairbench.py [-n NAMES] [-c COUNTFILE] FILE...     NAMES: comma-separated, in the order of LISTS

Each round of each position is a block: all lists ran there in random order. Ratio of sums after the slowest and
fastest eighth of each position's blocks are left out (by list); ranges by bootstrap over blocks within positions."""
import argparse
import collections
import random

ap = argparse.ArgumentParser()
ap.add_argument("-n", default="")
ap.add_argument("-c")
ap.add_argument("files", nargs="+")
a = ap.parse_args()
t = collections.defaultdict(list)  # (position, list) -> times
evals = nodes = 0
for f in a.files:
    for l in open(f):
        i, r, k, _, ns, n, e, *_ = l.split("\t")
        t[int(i), int(k)].append(int(ns))
        if int(k) == 0 and r == "0":
            evals, nodes = evals + int(e), nodes + int(n)
pos, lists = sorted({i for i, _ in t}), sorted({k for _, k in t})
count = {}
if a.c:
    c = collections.defaultdict(lambda: [0] * 5)
    for l in open(a.c):
        v = l.split("\t")
        for j in range(len(v) - 7):
            c[int(v[2])][j] += int(v[7 + j])
    count = {k: [x / max(v[0], 1) for x in v[1:]] for k, v in c.items()}


def trimmed(v):
    v = sorted(v)
    d = len(v) // 8
    v = v[d : len(v) - d]
    return sum(v) / len(v)


def ratios(pick):
    s = [sum(trimmed([t[i, k][j] for j in pick[i]]) for i in pos) for k in lists]
    return [100 * (x / s[0] - 1) for x in s]


full = {i: range(len(t[i, lists[0]])) for i in pos}
mid = ratios(full)
rnd = random.Random(1)
boot = [ratios({i: rnd.choices(full[i], k=len(full[i])) for i in pos}) for _ in range(200)]
names = a.n.split(",") if a.n else []
ns = sum(trimmed(t[i, lists[0]]) for i in pos)
print(f"{len(pos)} positions, {len(full[pos[0]])} rounds, evaluations a node {evals / nodes:.3f}")
for j, k in enumerate(lists):
    b = sorted(x[j] for x in boot)
    c = count.get(k)
    print(f"{names[j] if j < len(names) else k:>16} {mid[j]:+6.2f} [{b[5]:+.2f}, {b[194]:+.2f}]" + (f"  rows changed {c[0]:.2f}, men looked up {c[1]:.2f}, blocked pairs looked up {c[2]:.2f}, relation rows {c[3]:.2f}" if c else ""))
