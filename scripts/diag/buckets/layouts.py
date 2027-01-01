#!/usr/bin/env python3
"""layouts.py LIB_RS OUTDIR: writes the bucket layouts of the study as files for `--king-buckets file:PATH` (see table.rs).
A layout here: a list of (faces a queen, first material, 32 king blocks counted from 0)."""
import re
import sys

src = open(sys.argv[1]).read()


def route(name):
    body = src[src.index(f"const {name}: Route = Route {{"):]
    nums = [[int(x) for x in re.findall(r"\d+", t)] for t in re.findall(r"mirrored\(\[(.*?)\]\)", body[:body.index("\n};")], re.S)]
    bands = [int(x) for x in re.findall(r"\d+", body[body.index("bands: [") + 8:body.index("],")])]
    return [(bands.index(i), t) for i, t in enumerate(nums)]


A = [(0, m, t) for m, t in route("ROUTE_A_NO_QUEEN")] + [(1, m, t) for m, t in route("ROUTE_A_QUEEN")]
A = [(q, m, [x - min(t) for x in t]) for q, m, t in A]
K16 = [int(x) for x in re.findall(r"\d+", re.search(r"KB16M_BUCKETS: \[u8; 64\] = mirrored\(\[(.*?)\]\)", src, re.S)[1])]
ONE = [0] * 32
K8 = [0, 0, 1, 1, 2, 2, 3, 3] + [4, 4, 5, 5] * 2 + [6, 6, 7, 7] * 4
K7 = [0, 0, 1, 1, 2, 2, 3, 3] + [4, 4, 5, 5] * 1 + [6] * 20
K5 = [0, 0, 1, 1, 2, 2, 3, 3] + [4] * 24
L = {
    "m1x": [(0, 0, ONE)],
    "b5": [(q, m, ONE) for q, m, _ in A],
    "k16": [(0, 0, K16)],
    "c32": [(q, m, k) for (q, m, _), k in zip(A, [K8, K7, K7, K5, K5])],
    "a64": A,
    # the same king blocks, ten bands
    "n122": [(0, 0, A[0][2]), (0, 3, A[0][2]), (0, 5, A[1][2]), (0, 8, A[2][2]), (0, 11, A[2][2])] + [(1, m, A[3][2]) for m in (0, 15, 20, 25)] + [(1, 28, A[4][2])],
    # the same bands, every king square without a queen, sixteen with one
    "f128": [(0, m, list(range(32))) for _, m, _ in A[:3]] + [(1, m, K16) for _, m, _ in A[3:]],
}


def write(name, extra, parts):
    n, blocks = 0, []
    for e in range(2 if extra else 1):
        tab = {}
        for q, m, t in parts:
            tab.setdefault(q, []).append((m, [n + x for x in t]))
            n += max(t) + 1
        tab.setdefault(1, tab[0])
        for q in (0, 1):
            for m in range(41):
                blocks.append([t for lo, t in tab[q] if lo <= m][-1])
    kb = max(n, 2)
    with open(f"{sys.argv[2]}/{name}", "w") as f:
        f.write(f"{extra} {kb}\n" + "\n".join(" ".join(map(str, b)) for b in blocks) + "\n")
    print(name, kb)


for k, v in L.items():
    write(k, 0, v)
for k, x in (("q128", 1), ("w128", 2), ("r128", 3), ("o128", 4), ("p128", 5)):
    write(k, x, A)
for k, x in (("w10", 2), ("q10", 1)):
    write(k, x, L["b5"])
