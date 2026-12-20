"""Compare early quiet search at equal nodes using a --features tune build."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import random
import subprocess

ARMS = {"main": (0, 0), "repeat": (0, 0), "retry": (25, 0), "upfront": (0, 25)}


def measure(item, engine):
    game, position = item
    rng = random.Random(game + 1220)
    with subprocess.Popen([engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        proc.stdin.write("setoption name Hash value 16\nsetoption name OwnBook value false\n")

        def go(position, budget, arm="main", move=None):
            retry, upfront = ARMS[arm]
            restriction = f" searchmoves {move}" if move else ""
            proc.stdin.write(f"setoption name LmrRetryMargin value {retry}\n"
                             f"setoption name LmrUpfrontMargin value {upfront}\n"
                             f"ucinewgame\nposition {position}\ngo nodes {budget}{restriction}\n")
            proc.stdin.flush()
            last = None
            for line in proc.stdout:
                s = line.split()
                if s[:2] == ["info", "depth"] and "pv" in s:
                    last = [int(s[2]), s[4], int(s[5]), int(s[7])]
                if s[:1] == ["bestmove"]:
                    if not last or s[1] == "0000":
                        raise ValueError(f"No completed search for {position}")
                    return [s[1], *last]
            raise RuntimeError("engine exited during search")

        if position == "startpos" or position.startswith("fen "):
            position += " moves"
        rows = []
        for ply in range(36):
            best = go(position, rng.randrange(3500, 12000))[0]
            position += " " + best
            if ply not in (19, 35):
                continue
            trials = [(budget, arm) for budget in (50000, 200000) for arm in ARMS]
            rng.shuffle(trials)
            played = {f"{budget}-{arm}": go(position, budget, arm) for budget, arm in trials}
            for budget in (50000, 200000):
                assert played[f"{budget}-main"] == played[f"{budget}-repeat"], position
            reference = [go(position, budget) for budget in (400000, 800000)]
            moves = sorted({r[0] for r in played.values()})
            scores = {move: [go(position, budget, move=move) for budget in (150000, 300000)]
                      for move in moves} if len(moves) > 1 else {}
            rows.append(dict(game=game, position=position, played=played, reference=reference, scores=scores))
        proc.stdin.write("quit\n")
        proc.stdin.flush()
    if proc.returncode:
        raise RuntimeError(f"engine exited {proc.returncode}")
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", default="./target/release/rustduck")
    parser.add_argument("--workers", type=int, default=1)
    args = parser.parse_args()
    roots = [s for s in Path("scripts/openings.txt").read_text().splitlines() if s and not s.startswith("#")]
    with ThreadPoolExecutor(args.workers) as pool:
        for game in pool.map(lambda item: measure(item, args.engine), enumerate(roots)):
            for row in game:
                print(json.dumps(row), flush=True)
