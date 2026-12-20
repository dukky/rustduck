"""Sample one reduced fail-low per replay. Run from repo root after
cargo build --release --features probe-quiets. JSONL output goes to stdout.
"""
import argparse
import concurrent.futures
import hashlib
import json
from pathlib import Path
import random
import re
import subprocess
import sys


def positions():
    for i, line in enumerate(Path("scripts/openings.txt").read_text().splitlines()):
        if line and not line.startswith("#"):
            yield f"opening-{i}", line
    for line in Path("scripts/diag/clover-misses.epd").read_text().splitlines():
        if line and not line.startswith("#"):
            game = re.search(r"run (\d+).*?game (\d+) ply", line)
            yield "miss-" + "-".join(game.groups()), "fen " + " ".join(line.split()[:4]) + " 0 1"


def search(p, pos, nodes, target=0, arm=0, mode="all"):
    p.stdin.write(f"ucinewgame\nposition {pos}\nprobe {target} {arm} {mode}\ngo nodes {nodes}\n")
    p.stdin.flush()
    row = counts = None
    for line in p.stdout:
        if line.startswith("probe_counts "):
            counts = list(map(int, line.split()[1:]))
        elif line.startswith("probe_row "):
            row = line.split()[1:]
        elif line.startswith("bestmove "):
            if counts is None or (target and (not row or row[-1] != "0")):
                raise RuntimeError(f"incomplete replay at {pos} {target=} {arm=}")
            return line.split()[1], counts, row
    raise RuntimeError("engine exited early")


def measure(item, args):
    game, pos = item
    seed = int.from_bytes(hashlib.sha256(game.encode()).digest()[:8], "big")
    with subprocess.Popen([args.engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as p:
        p.stdin.write("setoption name Hash value 16\nsetoption name OwnBook value false\n")
        if pos.startswith("startpos"):
            for _ in range(14):
                move, _, _ = search(p, pos, 3000)
                if move == "0000":
                    raise RuntimeError(f"early terminal: {pos}")
                pos += (" moves " if pos == "startpos" else " ") + move
        _, counts, _ = search(p, pos, args.nodes, mode=args.mode)
        n = counts[0]
        sample = random.Random(seed).sample(range(1, n + 1), min(n, args.samples))
        rows = []
        for i, ordinal in enumerate(sample):
            def replay(arm):
                return search(p, pos, args.nodes + 2_000_000, ordinal, arm, args.mode)[2]

            full = replay(2)
            one = replay(1)
            alpha = int(full[7])
            checks = [one]
            if i == 0:
                ctrl = replay(0)
                if ctrl != replay(0) or ctrl[-3] != ctrl[9]:
                    raise RuntimeError("control mismatch")
                checks.append(ctrl)
            deeper = None
            if int(full[-3]) > alpha or int(one[-3]) > alpha:
                deeper = replay(3)
                checks.append(deeper)
            if any(r[:-4] != full[:-4] for r in checks):
                raise RuntimeError(f"prefix mismatch: {pos} {ordinal}")
            rows.append([ordinal, *full[:-4], *one[-3:-1], *full[-3:-1],
                         *(deeper[-3:-1] if deeper else [None, None])])
        p.stdin.write("quit\n")
        p.stdin.flush()
    if p.returncode:
        raise RuntimeError(f"engine exit {p.returncode}")
    return dict(game=game, held_out=seed % 3 == 0, position=pos, counts=counts, rows=rows,
                mode=args.mode, nodes=args.nodes)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--engine", default="./target/release/rustduck")
    ap.add_argument("--nodes", type=int, default=80000)
    ap.add_argument("--samples", type=int, default=20)
    ap.add_argument("--workers", type=int, default=1)
    ap.add_argument("--mode", choices=("all", "near"), default="all")
    a = ap.parse_args()
    with concurrent.futures.ThreadPoolExecutor(a.workers) as pool:
        jobs = [pool.submit(measure, item, a) for item in positions()]
        for i, job in enumerate(concurrent.futures.as_completed(jobs), 1):
            data = job.result()
            print(json.dumps(data), flush=True)
            print(i, data["game"], data["counts"], file=sys.stderr, flush=True)


if __name__ == "__main__":
    main()
