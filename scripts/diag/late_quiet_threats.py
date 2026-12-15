#!/usr/bin/env python3
"""Compare late-quiet threat rules with a same-rank control in a fixed-node trace."""

import argparse
from collections import defaultdict
import json
from pathlib import Path


RULES = ("enters_attack", "loses_exchange", "both")


def iteration_signatures(engine):
    return {depth: row[:1] + row[2:] for depth, row in engine["iters"].items()}


def scores(trace):
    counts = defaultdict(dict)
    total = None
    for kind, *fields in trace:
        if kind == "quiet-total":
            assert total is None
            total = int(fields[0])
        elif kind == "quiet-threat":
            index, *row = map(int, fields)
            stratum, flags = divmod(index, 4)
            assert len(row) == 7 and flags not in counts[stratum]
            counts[stratum][flags] = row
    assert total is not None
    return total, counts


def measure(counts):
    for stratum, cells in counts.items():
        depth = stratum // (2 * 64) + 1
        eligible = sum(row[0] for row in cells.values())
        for i, rule in enumerate(RULES):
            mask = i + 1
            selected = [row for flags, row in cells.items() if flags & mask == mask]
            actual = [sum(row[j] for row in selected) for j in range(4)]
            outer = sum(row[4 + i] for row in selected)
            # The control draws the same number of moves from this position,
            # depth, searched rank, and expected cut-node class.
            fraction = actual[0] / eligible
            control = [fraction * sum(row[j] for row in cells.values()) for j in range(1, 4)]
            yield depth, rule, [eligible, *actual, outer, *control]


def report(path):
    totals = defaultdict(int)
    groups = defaultdict(lambda: [0] * 9)
    positions = set()
    iterations = 0
    with path.open() as cases:
        for line in cases:
            case = json.loads(line)
            cohort, name = case["cohort"], case["name"]
            assert name not in positions, name
            positions.add(name)
            base, other = case["base"], case["other"]
            assert base["best"] == other["best"], name
            assert iteration_signatures(base) == iteration_signatures(other), name
            iterations += len(base["iters"])
            total, counts = scores(other["trace"])
            for scope in ("all", cohort):
                totals[scope] += total
                for depth, rule, measures in measure(counts):
                    for label in ("all_depths", f"depth_{depth}"):
                        row = groups[scope, label, rule]
                        for i, value in enumerate(measures):
                            row[i] += value

    print(f"matched positions {len(positions)}, matched iterations {iterations}")
    print("scope,depth,rule,total_nodes,eligible,flagged,cutoffs,improved_best,raw_nodes,"
          "outer_nodes,control_cutoffs,control_improved_best,control_raw_nodes")
    for (scope, depth, rule), row in sorted(groups.items()):
        print(scope, depth, rule, totals[scope], *row[:6],
              *(f"{value:.2f}" for value in row[6:]), sep=",")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    report(parser.parse_args().trace)
