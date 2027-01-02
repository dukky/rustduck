"""Boundary regression for disagreement-0102 fit.py at 724009ee. No game data needed."""
from bisect import bisect_left, bisect_right
from itertools import accumulate
from random import Random


def grouped(rows, budget, undo, original=False):
    # Rows are already sorted. Entries are (error weight, node cost, resample count).
    errors = [i for i, (e, _, _) in enumerate(rows) if e]
    blocks = [0] * (len(errors) + 1)
    for i, (_, cost, copies) in enumerate(rows):
        blocks[bisect_left(errors, i)] += cost * copies
    costs = list(accumulate(blocks))
    totals = list(accumulate(rows[i][0] * rows[i][2] for i in errors))
    if undo:
        if not budget:
            return 0
        return costs[bisect_left(totals, budget)]
    k = bisect_right(totals, budget)
    # Block k ends at the first error that cannot be afforded, or the tail.
    if original or k == len(errors):
        return costs[k]
    _, cost, copies = rows[errors[k]]
    return costs[k] - cost * copies


def direct(rows, budget, undo):
    errors = nodes = 0
    for weight, cost, copies in rows:
        if (errors >= budget if undo else errors + weight * copies > budget):
            break
        errors += weight * copies
        nodes += cost * copies
    return nodes


if __name__ == '__main__':
    case = [(0, 10, 1), (1, 20, 1), (0, 30, 1), (1, 40, 1)]
    assert grouped(case, 1, False, True) == 100
    assert grouped(case, 1, False) == direct(case, 1, False) == 60
    assert grouped(case, 1, True) == direct(case, 1, True) == 30
    rng = Random(102)
    for _ in range(2000):
        rows = [(rng.choice([0, 0, 1, 8, 50]), rng.randrange(100), rng.randrange(4))
                for _ in range(rng.randrange(30))]
        limit = sum(e * copies for e, _, copies in rows)
        for budget in [0, limit, rng.random() * limit]:
            for undo in (False, True):
                assert grouped(rows, budget, undo) == direct(rows, budget, undo)
    print('original 100, correct 60, undo 30. All 12,000 weighted checks passed.')
