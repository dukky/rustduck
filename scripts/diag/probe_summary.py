"""Summarize a single probe_quiets.py JSONL run. Keep modes separate."""
import json
import sys


def summarize(games):
    counts = [sum(col) for col in zip(*(g["counts"] for g in games))]
    print(len(games), "roots, eligible, refreshes, multi-chunk, intermediate bytes:", counts)
    # The ordinal is uniform without replacement within a root, so each
    # observation represents population / sample size visits there.
    samples = [(r, g["counts"][0] / len(g["rows"])) for g in games for r in g["rows"]]
    for name, k in [("one", 21), ("full", 23)]:
        cost = hits = confirmed = 0
        events = stable = 0
        for row, weight in samples:
            alpha = int(row[8])
            cost += int(row[k + 1]) * weight
            if int(row[k]) > alpha:
                hits += weight
                events += 1
                if int(row[25]) > alpha:
                    confirmed += weight
                    stable += 1
        print(name, "samples", len(samples), "hits", events, "confirmed", stable,
              "weighted extra nodes", round(cost), "hits and confirmed per million",
              (round(hits * 1e6 / cost, 2), round(confirmed * 1e6 / cost, 2)) if cost else None)


if __name__ == "__main__":
    for path in sys.argv[1:]:
        with open(path) as f:
            data = list(map(json.loads, f))
        if len({(g["game"], g["position"]) for g in data}) != len(data):
            raise ValueError("use one run per file")
        for held in (False, True):
            print(path, "held-out" if held else "development")
            summarize([g for g in data if g["held_out"] == held])
