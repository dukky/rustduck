"""Compare a known search loser at matched root budgets with a black-box judge."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import json
from pathlib import Path
import subprocess

from lmr_budget_replay import positions


def compare(item, engines):
    index, position = item
    with ExitStack() as stack:
        procs = [stack.enter_context(subprocess.Popen(
            [engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )) for engine in engines]
        for proc in procs:
            proc.stdin.write("setoption name Threads value 1\nsetoption name Hash value 16\n")

        def go(proc, nodes, move=None):
            root = f" searchmoves {move}" if move else ""
            proc.stdin.write(f"ucinewgame\nposition {position}\ngo nodes {nodes}{root}\n")
            proc.stdin.flush()
            score = None
            for line in proc.stdout:
                fields = line.split()
                if fields[:2] == ["info", "depth"] and "score" in fields and "pv" in fields:
                    i = fields.index("score")
                    score = (fields[i + 1], int(fields[i + 2]))
                elif fields[:1] == ["bestmove"]:
                    if score is None or fields[1] == "0000":
                        raise RuntimeError(f"unfinished search at root {index}")
                    return fields[1], score
            raise RuntimeError(f"engine exited early at root {index}")

        decisions = {}
        try:
            for budget in (80000, 250000):
                decisions[budget] = [go(proc, budget) for proc in procs[:2]]
            moves = set()
            for base, candidate in decisions.values():
                if base[0] != candidate[0]:
                    moves.update((base[0], candidate[0]))
            ratings = {move: [go(procs[2], budget, move)[1] for budget in (300000, 900000)]
                       for move in sorted(moves)}
        finally:
            for proc in procs:
                if proc.poll() is None:
                    proc.stdin.write("quit\n")
                    proc.stdin.flush()
            for proc in procs:
                if proc.wait(timeout=10):
                    raise RuntimeError(f"{proc.args[0]} exited {proc.returncode} at root {index}")
    return dict(index=index, position=position, decisions=decisions, ratings=ratings)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("epd", type=Path)
    parser.add_argument("base")
    parser.add_argument("candidate")
    parser.add_argument("judge")
    parser.add_argument("--roots", type=int, default=64)
    parser.add_argument("--workers", type=int, default=2)
    parser.add_argument("--seed", type=int, default=122102)
    args = parser.parse_args()
    engines = args.base, args.candidate, args.judge
    with ThreadPoolExecutor(args.workers) as pool:
        for result in pool.map(lambda item: compare(item, engines), positions(args.epd, args.roots, args.seed)):
            print(json.dumps(result), flush=True)


if __name__ == "__main__":
    main()
