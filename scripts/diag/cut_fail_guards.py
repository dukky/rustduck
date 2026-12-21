"""Test guards against the original search and the aggressive policy."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path

from cut_fail_causal import run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", type=Path, help="root calibration JSONL")
    parser.add_argument("--engine", default="./target/release/rustduck")
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--budget", type=int, default=250000)
    parser.add_argument("--depth", action="store_true")
    args = parser.parse_args()
    arms = {"main": ((1 << 64) - 1, ""), "aggressive": (0, ""),
            "tt": (0, "tt"), "position": (0, "position")}

    def measure(root):
        rows = {}
        for arm, (target, guard) in arms.items():
            result = run(args.engine, root["position"], args.budget, target, guard, args.depth)
            last = result["curve"][-1]
            rows[arm] = dict(move=result["move"], depth=int(last[1]),
                             nodes=int(last[last.index("nodes") + 1]), events=len(result["events"]))
        return dict(index=root["index"], position=root["position"], results=rows)

    with args.roots.open() as handle, ThreadPoolExecutor(args.workers) as pool:
        for row in pool.map(measure, map(json.loads, handle)):
            print(json.dumps(row), flush=True)


if __name__ == "__main__":
    main()
