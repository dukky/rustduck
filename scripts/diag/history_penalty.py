"""Fixed-node quiet history diagnostic. Build --release --features tune.

Read probe-all-1220.jsonl roots from the diag-reduced-quiets branch.
Output per-root JSONL. This measures agreement, not strength.
"""
from concurrent.futures import ThreadPoolExecutor
import argparse
import json
import random
import subprocess

ARMS = {"standard": (100, 100), "repeat": (100, 100),
        "lighter": (50, 100), "heavier": (150, 100), "other": (100, 50)}


def run(engine, root):
    with subprocess.Popen([engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        p.stdin.write("setoption name Hash value 16\nsetoption name OwnBook value false\n")

        def search(arm, nodes):
            reduced, verified = ARMS[arm]
            p.stdin.write(f"setoption name ReducedMalusPct value {reduced}\n"
                          f"setoption name VerifiedMalusPct value {verified}\n"
                          f"ucinewgame\nposition {root['position']}\ngo nodes {nodes}\n")
            p.stdin.flush()
            last = None
            for line in p.stdout:
                if line.startswith("info depth ") and " pv " in line:
                    fields = line.split()
                    last = [int(fields[2]), fields[4], int(fields[5]), int(fields[7])]
                if line.startswith("bestmove ") and last:
                    return [line.split()[1], *last]
            raise RuntimeError("search terminated early")

        jobs = [(arm, n) for n in (25000, 100000) for arm in ARMS]
        random.Random(root["game"]).shuffle(jobs)
        rows = {f"{arm}-{n}": search(arm, n) for arm, n in jobs}
        for n in (25000, 100000):
            if rows[f"standard-{n}"] != rows[f"repeat-{n}"]:
                raise RuntimeError(f"non-deterministic control at {root['game']}")
        rows["reference"] = search("standard", 500000)
        p.stdin.write("quit\n")
        p.stdin.flush()
    if p.returncode:
        raise RuntimeError(f"engine exit {p.returncode}")
    return {k: root[k] for k in ("game", "position", "held_out")} | {"results": rows}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots")
    parser.add_argument("--engine", default="./target/release/rustduck")
    parser.add_argument("--workers", type=int, default=1)
    args = parser.parse_args()
    with open(args.roots) as f, ThreadPoolExecutor(args.workers) as pool:
        for result in pool.map(lambda r: run(args.engine, r), map(json.loads, f)):
            print(json.dumps(result), flush=True)
