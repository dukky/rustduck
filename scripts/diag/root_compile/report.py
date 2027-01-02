"""Aggregate squared errors, resampling whole searches with both views together."""
import random
from pathlib import Path

groups = {}
for line in Path(__file__).with_name("results.txt").read_text().splitlines():
    root, side, pieces, count, near, *errors = map(float, line.split())
    assert len(errors) == 35
    groups.setdefault(int(root), {})[int(side)] = [count, near, *errors]
assert sorted(groups) == list(range(12, 40))
roots = [[a+b for a, b in zip(g[0], g[1])] for g in groups.values()]


def totals(sample):
    return list(map(sum, zip(*sample)))


def removed(row, offset, index):
    return 100 * (1 - row[offset + index] / row[offset])


rng = random.Random(102)
total = totals(roots)
print("Boards and nearby pairs", int(total[0]/2), int(total[1]/2))
print("Mean departures, arrivals, DD, DA, AA", [round(x / total[0], 2) for x in total[2:7]])
draws = [totals(rng.choices(roots, k=len(roots))) for _ in range(5000)]
for i, name in enumerate(["global", "root", "+64", "+256", "+1024", "global+1024",
                          "+1024 changes", "first+occ", "fixed", "fixed+occ", "no AA", "no DD", "cross only", "no cross"], 1):
    print(name, end=" ")
    for col in (7, 22):
        b = sorted(removed(row, col, i) for row in draws)
        print(f"{removed(total, col, i):.1f} [{b[125]:.1f}, {b[4874]:.1f}]", end=" ")
    print()
