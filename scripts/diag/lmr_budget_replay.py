"""Replay sampled reduced quiets with the same pre-search state.

Build with cargo build --release --features probe-quiets, and pass an EPD
suite. Each row records the original probe, one ply less and one ply more.
Recheck disagreements beyond the normal verification depth.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import random
import subprocess


def positions(path, count, seed):
    rng = random.Random(seed)
    roots = []
    with path.open() as epd:
        for index, line in enumerate(line for line in epd if line.strip() and not line.startswith("#")):
            root = "fen " + " ".join(line.split()[:4]) + " 0 1"
            if index < count:
                roots.append((index, root))
            else:
                slot = rng.randrange(index + 1)
                if slot < count:
                    roots[slot] = (index, root)
    return roots


def measure(item, args):
    index, position = item
    rng = random.Random(args.seed + index)
    with subprocess.Popen([args.engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        proc.stdin.write("setoption name Hash value 16\nsetoption name OwnBook value false\n")

        def go(target, delta, scope):
            nodes = args.nodes + (500_000 if target else 0)
            proc.stdin.write(f"ucinewgame\nposition {position}\nprobe {target} {delta} {scope}\ngo nodes {nodes}\n")
            proc.stdin.flush()
            count = row = None
            priority = []
            for line in proc.stdout:
                if line.startswith("probe_row "):
                    row = line.split()[1:]
                elif target == 0 and line.startswith("probe_priority "):
                    priority.append(int(line.split()[1]))
                elif line.startswith("probe_count "):
                    count = int(line.split()[1])
                elif line.startswith("bestmove "):
                    if count is None or target and (row is None or row[-1] != "0"):
                        raise RuntimeError(f"incomplete replay on root {index}, {scope} {target=} {delta=}")
                    return count, row, priority
            raise RuntimeError("engine exited early")

        results = {}
        for scope in ("all", "failed-cut"):
            count, _, priority = go(0, 0, scope)
            population = priority if args.priority else range(1, count + 1)
            samples = rng.sample(population, min(args.samples, len(population)))
            rows = []
            for ordinal in samples:
                original = go(ordinal, 0, scope)[1]
                if not rows and original != go(ordinal, 0, scope)[1]:
                    raise RuntimeError(f"duplicate mismatch on root {index}")
                cheap = go(ordinal, -1, scope)[1]
                deeper = go(ordinal, 1, scope)[1]
                alpha = int(original[7])
                sides = {int(row[-3]) > alpha for row in (original, cheap, deeper)}
                reference = go(ordinal, 2, scope)[1] if len(sides) > 1 else None
                for row in (cheap, deeper, reference):
                    if row and row[:-3] != original[:-3]:
                        raise RuntimeError(f"prefix mismatch on root {index}, {scope}, {ordinal}")
                rows.append(dict(
                    ordinal=ordinal, prefix=original[:-3],
                    original=list(map(int, original[-3:-1])),
                    cheap=list(map(int, cheap[-3:-1])),
                    deeper=list(map(int, deeper[-3:-1])),
                    reference=list(map(int, reference[-3:-1])) if reference else None,
                ))
            results[scope] = dict(count=len(population), census=count, rows=rows)
        proc.stdin.write("quit\n")
        proc.stdin.flush()
    if proc.returncode:
        raise RuntimeError(f"engine exit {proc.returncode}")
    return dict(index=index, position=position, held_out=index % 3 == 0,
                priority=args.priority, nodes=args.nodes, results=results)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("epd", type=Path)
    parser.add_argument("--engine", default="./target/release/rustduck")
    parser.add_argument("--roots", type=int, default=60)
    parser.add_argument("--samples", type=int, default=12)
    parser.add_argument("--nodes", type=int, default=80000)
    parser.add_argument("--workers", type=int, default=2)
    parser.add_argument("--priority", action="store_true",
                        help="sample probes costing 16+ nodes or scoring within 32 points of alpha or above")
    parser.add_argument("--seed", type=int, default=122101)
    args = parser.parse_args()
    with ThreadPoolExecutor(args.workers) as pool:
        for result in pool.map(lambda item: measure(item, args), positions(args.epd, args.roots, args.seed)):
            print(json.dumps(result), flush=True)


if __name__ == "__main__":
    main()
