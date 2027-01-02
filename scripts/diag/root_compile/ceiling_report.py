"""Score the root compiler replay. The first 24 roots fit the ordinary head."""

from collections import defaultdict
from itertools import combinations
from math import fsum
from pathlib import Path
import random
import sys


def fit(rows, dim, ridge):
    """Small regularised least-squares solve with partial pivoting."""
    matrix = [[0.0] * (dim + 1) for _ in range(dim)]
    for x, y in rows:
        for i, xi in enumerate(x):
            row = matrix[i]
            for j in range(i + 1):
                row[j] += xi * x[j]
            row[-1] += xi * y
    for i in range(dim):
        for j in range(i):
            matrix[j][i] = matrix[i][j]
        matrix[i][i] += ridge
    for i in range(dim):
        pivot = max(range(i, dim), key=lambda j: abs(matrix[j][i]))
        matrix[i], matrix[pivot] = matrix[pivot], matrix[i]
        row = matrix[i]
        divisor = row[i]
        for j in range(i, dim + 1):
            row[j] /= divisor
        for k, other in enumerate(matrix):
            if k != i:
                scale = other[i]
                for j in range(i, dim + 1):
                    other[j] -= scale * row[j]
    return [row[-1] for row in matrix]


def features(fen):
    board = fen.split()[0]
    i = 0
    result = set()
    for char in board.replace("/", ""):
        if char.isdigit():
            i += int(char)
        else:
            result.add("PNBRQKpnbrqk".index(char) * 64 + i)
            i += 1
    return result


def product_models(root_fen, early):
    root = features(root_fen)
    rng = random.Random(20270102)
    vectors = [[[rng.choice((-0.25, 0.25)) for _ in range(32)] for _ in range(768)]
               for _ in range(2)]

    def encode(fen):
        board = features(fen)
        edits = [(i, 1) for i in sorted(board - root)] + [(i, -1) for i in sorted(root - board)]
        return edits, (1 if fen.split()[1] == "w" else -1)

    def sums(edits):
        a, b = ([1.0] * 32 for _ in range(2))
        for i, sign in edits:
            for j, (left, right) in enumerate(zip(vectors[0][i], vectors[1][i])):
                a[j] += sign * left
                b[j] += sign * right
        return a, b

    def products(a, b):
        return [x * y - 1.0 for x, y in zip(a, b)]

    training = [(edits, side * (e - a)) for e, _, a, fen, _ in early
                for edits, side in [encode(fen)]]
    fixed = fit(((products(*sums(edits)), y) for edits, y in training), 32, 4.0)
    weights = fit(((products(*sums(edits)), y / 64) for edits, y in training), 32, 40.0)

    def predict(fen, weights):
        edits, side = encode(fen)
        return side * fsum(x * w for x, w in zip(products(*sums(edits)), weights))

    # Save the fixed and fitted outputs against the same later boards below.
    initial = [[v.copy() for v in table] for table in vectors]
    for epoch in range(12):
        rng.shuffle(training)
        rate = 0.025 / (1 + epoch / 4)
        for edits, target in training:
            left, right = sums(edits)
            x = products(left, right)
            error = max(-2, min(2, fsum(v * w for v, w in zip(x, weights)) - target / 64))
            step = rate / (1 + len(edits))
            for i, sign in edits:
                for j, w in enumerate(weights):
                    for v, opposite in ((0, right), (1, left)):
                        current = vectors[v][i][j]
                        delta = error * sign * opposite[j] * w + 0.05 * (current - initial[v][i][j])
                        vectors[v][i][j] = max(-1, min(1, current - step * delta))
            for j, value in enumerate(x):
                weights[j] -= step * (error * value + 0.1 * weights[j])

    learned = vectors

    def compare(fen):
        nonlocal vectors
        vectors = initial
        a = predict(fen, fixed)
        vectors = learned
        return a, 64 * predict(fen, weights)

    return compare


def read(path):
    roots = {}
    moves = {}
    groups = defaultdict(lambda: defaultdict(list))
    for line in path.read_text().splitlines():
        tag, key, *fields = line.split("\t")
        if tag == "R":
            roots[key] = fields[0]
        elif tag == "M":
            moves[key] = fields
        elif tag == "B":
            group, exact, frozen, ablated, fen, *hidden = fields
            groups[key][int(group)].append((int(exact), int(frozen), int(ablated), fen,
                                            list(map(float, hidden))))
        else:
            raise ValueError(f"unrecognised record {tag}")
    return roots, moves, groups


def main(path):
    roots, moves, groups = read(path)
    train, test = list(roots)[:24], list(roots)[24:]
    if not test:
        raise ValueError("need more than 24 roots")
    training = [r for k in train for rows in groups[k].values() for r in rows]
    fit_boards = {r[3].rsplit(" ", 2)[0] for r in training}
    ordinary = fit(((h, e - a) for e, _, a, _, h in training), len(training[0][-1]), 0.1)
    names = ("Ablated", "Frozen", "Refitted ordinary output", "32 products, fitted readout",
             "32 products, fitted factors and readout")
    search_changes = [sum(moves[k][i] != moves[k][0] for k in test) for i in (1, 2)]
    print(f"Roots: {len(train)} refit, {len(test)} held out; {len(training)} refit rows")
    print(f"25k best move changed: frozen {search_changes[0]}/{len(test)}, ablated {search_changes[1]}/{len(test)}")
    parents = children = comparisons = 0
    top_agreement = [0] * len(names)
    errors = []
    for k in test:
        early = groups[k][0]
        early_boards = {r[3].rsplit(" ", 2)[0] for r in early}
        predict = product_models(roots[k], early)
        root_errors = [0.0] * len(names)
        for group, siblings in groups[k].items():
            if group == 0:
                continue
            scores = []
            for e, f, a, fen, h in siblings:
                board = fen.rsplit(" ", 2)[0]
                if board in early_boards or board in fit_boards:
                    continue
                scores.append((e, a, f, a + fsum(x * w for x, w in zip(h, ordinary)),
                               *(a + correction for correction in predict(fen))))
            if len(scores) < 2:
                continue
            parents += 1
            children += len(scores)
            # Child evaluations are from the opponent's perspective.
            for i in range(len(names)):
                best = min(scores, key=lambda s: s[i + 1])
                top_agreement[i] += best[0] == min(s[0] for s in scores)
            for x, y in combinations(scores, 2):
                comparisons += 1
                target = x[0] - y[0]
                for i in range(len(names)):
                    root_errors[i] += (x[i + 1] - y[i + 1] - target) ** 2
        errors.append(root_errors)
    print(f"Later legal siblings: {parents} parents, {children} children, {comparisons} pair differences")
    totals = list(map(sum, zip(*errors)))
    rng = random.Random(20270102)
    draws = [list(map(sum, zip(*rng.choices(errors, k=len(errors))))) for _ in range(5000)]
    for i, (name, error) in enumerate(zip(names, totals)):
        intervals = sorted(1 - draw[i] / draw[0] for draw in draws if draw[0] > 0)
        low, high = (intervals[int((len(intervals) - 1) * q)] for q in (0.025, 0.975))
        print(f"{name}: RMSE {(error / comparisons) ** 0.5:.3f}, "
              f"recovery {1-error/totals[0]:.1%} [{low:.1%}, {high:.1%}], "
              f"top move {top_agreement[i]}/{parents}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
