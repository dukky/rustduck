#!/usr/bin/env python3
"""score.py PGN NAME: Elo of NAME by pairs of games (an opening with both colours), 95%; and how games ended."""
import collections, math, re, sys
rounds, ends = collections.defaultdict(list), collections.Counter()
for g in open(sys.argv[1]).read().split("[Event ")[1:]:
    t = dict(re.findall(r'^\[(\w+) "(.*)"\]', g, re.M))
    if t["Result"] == "*":
        continue
    w = {"1-0": 1.0, "0-1": 0.0}.get(t["Result"], 0.5)
    rounds[t["Round"].split(".")[0]].append((w if t["White"] == sys.argv[2] else 1 - w, t["White"], t["FEN"]))
    ends[t.get("Termination", "?")] += 1
pairs = [r for r in rounds.values() if len(r) == 2]
assert all(a[1] != b[1] and a[2] == b[2] for a, b in pairs), "not pairs of one opening"
x = [(a[0] + b[0]) / 2 for a, b in pairs]
n = len(x); m = sum(x) / n; s = math.sqrt(sum((v - m) ** 2 for v in x) / (n - 1) / n)
elo = lambda p: -400 * math.log10(1 / p - 1)
print(f"{2 * n} games, {len(rounds) - n} rounds without a pair; pairs 0 to 2 points: {[sum(v == k / 4 for v in x) for k in range(5)]}")
print(f"score {m:.4f}, Elo {elo(m):+.1f} [{elo(m - 1.96 * s):+.1f}, {elo(m + 1.96 * s):+.1f}]; ends: {dict(ends)}")
