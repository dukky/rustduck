#!/usr/bin/env python3
"""Check fixed-node trace parity and report singular verification costs."""

import argparse
from collections import defaultdict
import json
from pathlib import Path


def signature(engine):
    return engine["best"], {depth: row[:1] + row[2:] for depth, row in engine["iters"].items()}


def report(path):
    totals = defaultdict(lambda: [0] * 10)
    positions = set()
    iterations = 0
    with path.open() as cases:
        for line in cases:
            case = json.loads(line)
            name = case["name"]
            assert name not in positions, name
            positions.add(name)
            assert signature(case["base"]) == signature(case["other"]), name
            iterations += len(case["base"]["iters"])
            reports = [row[1:] for row in case["other"]["trace"] if row[0] == "singular-reuse"]
            assert len(reports) == 1 and len(reports[0]) == 10, name
            for cohort in ("all", case["cohort"]):
                for i, value in enumerate(reports[0]):
                    totals[cohort][i] += int(value)

    print(f"matched positions {len(positions)}, matched iterations {iterations}")
    print("cohort,scope,total_nodes,calls,disagreements,outer_nodes,node_share_pct")
    for cohort, counts in sorted(totals.items()):
        total = counts[0]
        for i, scope in enumerate(("all", "compatible", "same_depth")):
            calls, disagreements, outer = counts[1 + 3 * i:4 + 3 * i]
            print(cohort, scope, total, calls, disagreements, outer,
                  f"{100 * outer / total:.4f}", sep=",")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    report(parser.parse_args().trace)
