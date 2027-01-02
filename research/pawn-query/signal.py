"""Compare scores on exactly the earlier compiler study's siblings."""
from collections import defaultdict
from itertools import combinations
from pathlib import Path
import random
import sys

names = "ablated P-exact P-query P-no-block N-exact N-only P-minor P-king P-heavy split P-query+N frozen".split()
groups = defaultdict(lambda: defaultdict(list))
scores = iter(Path("tmp/parts/scores").read_text().splitlines())
for line in Path(sys.argv[1]).read_text().splitlines():
    fields = line.split("\t")
    if fields[0] == "B":
        row = [int(x) for x in next(scores).split()]
        assert row[:2] == [int(fields[3]), int(fields[5])]
        groups[fields[1]][int(fields[2])].append((fields[6].rsplit(" ", 2)[0], row + [int(fields[4])]))
assert next(scores, None) is None and len(groups) == 64
exclude = {b for g in list(groups.values())[:24] for rows in g.values() for b, _ in rows}
roots = []
picks = [0] * len(names)
parents = pairs = 0
for g in list(groups.values())[24:]:
    skip = exclude | {b for b, _ in g[0]}
    err = [0] * len(names)
    for index, rows in g.items():
        if not index:
            continue
        a = [v for b, v in rows if b not in skip]
        if len(a) < 2:
            continue
        parents += 1
        for i in range(len(names)):
            picks[i] += min(a, key=lambda x: x[i+1])[0] == min(x[0] for x in a)
        for x, y in combinations(a, 2):
            pairs += 1
            for i in range(len(names)):
                err[i] += (x[i+1]-y[i+1]-x[0]+y[0])**2
    roots.append(err)
print("parents, comparisons", parents, pairs)
rng = random.Random(102)
samples = [list(map(sum, zip(*rng.choices(roots,k=40)))) for _ in range(5000)]
totals = list(map(sum, zip(*roots)))
for i, name in enumerate(names):
    v = sorted(100*(1-s[i]/s[0]) for s in samples)
    print(f"{name:12} {(totals[i]/pairs)**0.5:.2f} {100*(1-totals[i]/totals[0]):.1f} [{v[125]:.1f}, {v[4874]:.1f}] {picks[i]}")
for a,b in (("P-query+N","N-exact"),("P-query+N","frozen"),("P-query","P-exact"),("split","P-query")):
    i,j=names.index(a),names.index(b)
    effect=lambda s: 100*(s[j]-s[i])/s[0]
    v=sorted(map(effect,samples))
    print(f"{a} minus {b} {effect(totals):.1f} pp [{v[125]:.1f}, {v[4874]:.1f}]")
