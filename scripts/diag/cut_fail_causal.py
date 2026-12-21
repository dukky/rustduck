"""Restore the original reduction at one ordinal in a frozen failed-cut search."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess


def run(engine, position, budget, target, guard="", fixed_depth=False):
    limit = "depth" if fixed_depth else "nodes"
    command = f"setoption name Hash value 16\nsetoption name Threads value 1\nposition {position}\ngo {limit} {budget}\n"
    env = {**os.environ, "RD_CUT_CAUSAL": str(target), "RD_CUT_GUARD": guard}
    with subprocess.Popen([engine], env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        proc.stdin.write(command)
        proc.stdin.flush()
        events, curve = [], []
        for line in proc.stdout:
            fields = line.split()
            if fields[:1] == ["cut_event"]:
                events.append(fields[1:])
            elif fields[:2] == ["info", "depth"]:
                curve.append(fields[1:])
            elif fields[:1] == ["bestmove"]:
                proc.stdin.write("quit\n")
                proc.stdin.flush()
                if proc.wait(timeout=10):
                    raise RuntimeError(f"search exited {proc.returncode}")
                return dict(move=fields[1], events=events, curve=curve)
    raise RuntimeError("search exited without bestmove")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", type=Path, help="root calibration JSONL")
    parser.add_argument("--engine", default="./target/release/rustduck")
    parser.add_argument("--indices", nargs="+", type=int, required=True)
    parser.add_argument("--nodes", type=int, default=250000)
    parser.add_argument("--workers", type=int, default=3)
    parser.add_argument("--scan", action="store_true", help="record intact and all-off controls only")
    args = parser.parse_args()
    with args.roots.open() as handle:
        roots = {row["index"]: row["position"] for row in map(json.loads, handle)}
    with ThreadPoolExecutor(args.workers) as pool:
        for index in args.indices:
            position = roots[index]
            intact = run(args.engine, position, args.nodes, 0)
            normalize(intact, run(args.engine, position, args.nodes, 0))
            all_off = run(args.engine, position, args.nodes, (1 << 64) - 1)
            print(json.dumps(dict(root=index, intact=intact, all_off=all_off)), flush=True)
            if args.scan:
                continue

            def replay(event):
                result = run(args.engine, position, args.nodes, int(event[0]))
                if result["events"] != [event]:
                    raise RuntimeError(f"prefix mismatch at root {index}, event {event[0]}")
                return result

            for result in pool.map(replay, intact["events"]):
                print(json.dumps(dict(root=index, intervention=result)), flush=True)


def normalize(a, b):
    def signature(row):
        curve = [x[:x.index("time")] + x[x.index("pv"):] for x in row["curve"]]
        return row["move"], row["events"], curve
    if signature(a) != signature(b):
        raise RuntimeError("duplicate failed-cut control differs")


if __name__ == "__main__":
    main()
