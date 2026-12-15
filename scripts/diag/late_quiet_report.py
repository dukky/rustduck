#!/usr/bin/env python3
"""Summarize the traced depth-one to depth-three quiet searches."""
import argparse
import ast
from collections import defaultdict
import json
from pathlib import Path


def decode(index):
    index, gap = divmod(index, 3)
    index, protected = divmod(index, 2)
    index, rank = divmod(index, 3)
    depth, window = divmod(index, 3)
    return depth + 1, window, rank, protected, gap


def summary(path):
    groups = defaultdict(lambda: [0] * 10)
    total_nodes = defaultdict(int)
    records = defaultdict(int)
    iterations = 0
    for line in path.read_text().splitlines():
        case = json.loads(line)
        cohort = case["cohort"]
        base, diagnostic = case["base"], case["other"]
        assert base["best"] == diagnostic["best"], case["name"]
        fields = lambda engine: {
            depth: row[:1] + row[2:] for depth, row in engine["iters"].items()
        }
        assert fields(base) == fields(diagnostic), case["name"]
        iterations += len(base["iters"])
        totals = [row for row in diagnostic["trace"] if row[0] == "totals"]
        assert len(totals) == 1, case["name"]
        nodes = int(totals[0][1])
        for scope in ("all", cohort):
            total_nodes[scope] += nodes
            records[scope] += 1
        for row in diagnostic["trace"]:
            if row[0] != "cost":
                continue
            bucket = decode(int(row[1]))
            values = ast.literal_eval(" ".join(row[2:]))
            for scope in ("all", cohort):
                cell = groups[scope, bucket]
                for i, value in enumerate(values):
                    cell[i] += value
    print("matching searches", records["all"], "matching iterations", iterations)
    print("scope,filter,nodes,searched,raises,cutoffs,improved_best,first,retry,"
          "outer_first,outer_retry,shadow_first,shadow_retry")

    def report(scope, label, select):
        out = [0] * 10
        for (source, bucket), counts in groups.items():
            if source == scope and select(*bucket):
                out = [a + b for a, b in zip(out, counts)]
        print(scope, label, total_nodes[scope], *out, sep=",")

    for scope in total_nodes:
        report(scope, "all", lambda *args: True)
        report(scope, "shadow", lambda d, w, r, p, g: w != 0 and p == 0 and g == 2)
        for depth in range(1, 4):
            report(scope, f"depth{depth}", lambda d, w, r, p, g: d == depth)
            report(scope, f"shadow-depth{depth}",
                   lambda d, w, r, p, g: d == depth and w != 0 and p == 0 and g == 2)
        for rank in range(3):
            report(scope, f"shadow-rank{rank}",
                   lambda d, w, r, p, g: r == rank and w != 0 and p == 0 and g == 2)
        for window in (1, 2):
            report(scope, f"shadow-window{window}",
                   lambda d, w, r, p, g: w == window and p == 0 and g == 2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    summary(parser.parse_args().trace)
