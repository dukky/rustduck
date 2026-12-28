#!/usr/bin/env python3
"""Elo of the first engine from fastchess logs, by pairs, shards added up. an_match.py REPO DIR ..."""
import collections, glob, os, re, sys
sys.path.insert(0, sys.argv[1] + "/scripts")
import sprt
T, F = collections.defaultdict(lambda: [0] * 5), collections.Counter()
for d in sys.argv[2:]:
    for p in glob.glob(d + "/**/fastchess-*.log", recursive=True):
        k = os.path.basename(os.path.dirname(p))
        try: T[k] = [a + b for a, b in zip(T[k], sprt.ptnml_from_fastchess_log(p))]
        except ValueError as e: print("no result:", p, e); continue
        F[k] += len(re.findall(r"illegal|disconnect|stall|loses on time", open(p, errors="replace").read()))
for k, t in sorted(T.items()): print(k, 2 * sum(t), "games: %+.1f [%+.1f, %+.1f]" % sprt.elo_estimate(t), t, "faults", F[k])
