#!/usr/bin/env python3
"""Check shadow-search parity and summarize refutation-order opportunities."""

import argparse
from collections import defaultdict
import json
from pathlib import Path


def signature(engine):
    return engine["best"], {depth: row[:1] + row[2:] for depth, row in engine["iters"].items()}


def report(path):
    totals = defaultdict(lambda: [0] * 16)
    matches = set()
    iterations = 0
    with path.open() as trace:
        for line in trace:
            case = json.loads(line)
            name = case["name"]
            assert name not in matches, name
            matches.add(name)
            assert signature(case["base"]) == signature(case["other"]), name
            iterations += len(case["other"]["iters"])
            rows = [row[1:] for row in case["other"]["trace"] if row[0] == "singular-order"]
            assert len(rows) == 1 and len(rows[0]) == 16, name
            for cohort in ("all", case["cohort"]):
                for i, value in enumerate(rows[0]):
                    totals[cohort][i] += int(value)

    print(f"matched positions {len(matches)}, matched iterations {iterations}")
    print("cohort,scope,total_nodes,offered,tried,cutoffs,late_cutoffs,prefix_nodes,share_pct")
    for cohort, counts in sorted(totals.items()):
        total = counts[0]
        for i, scope in enumerate(("all", "previous_refutation", "child_tt")):
            row = counts[1 + 5 * i:6 + 5 * i]
            print(cohort, scope, total, *row, f"{100 * row[-1] / total:.4f}", sep=",")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    report(parser.parse_args().trace)
