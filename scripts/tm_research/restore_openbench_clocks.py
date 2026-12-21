#!/usr/bin/env python3
"""Restore asymmetric initial clocks stripped from verbose OpenBench PGN uploads."""

import argparse
import math
import re
from pathlib import Path


TAG = re.compile(r'^\[(\w+) "([^"]*)"\]$', re.MULTILINE)


def restore(header, base_seconds):
    tags = dict(TAG.findall(header))
    sides = {"WhiteTimeControl", "BlackTimeControl"} & tags.keys()
    if "TimeControl" in tags or len(sides) == 2:
        return header
    if sides:
        raise ValueError("only one per-side clock was present")
    scale = float(tags["ScaleFactor"])
    if not math.isfinite(scale) or scale <= 0:
        raise ValueError("invalid OpenBench scale factor")
    players = [tags[color].lower().rsplit("-", 1)[-1] for color in ("White", "Black")]
    if set(players) != base_seconds.keys():
        raise ValueError(f"unexpected OpenBench player roles: {players}")
    clocks = [f'[{color}TimeControl "{base_seconds[player] * scale:.2f}"]'
              for color, player in zip(("White", "Black"), players)]
    return "\n".join([header.rstrip(), *clocks])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pgn", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--dev-seconds", type=int, required=True)
    parser.add_argument("--base-seconds", type=int, required=True)
    args = parser.parse_args()
    seconds = {"dev": args.dev_seconds, "base": args.base_seconds}
    if min(seconds.values()) <= 0:
        parser.error("clock times must be positive")
    games = re.split(r'(?m)(?=^\[Event ")', args.pgn.read_text())
    with args.output.open("x") as output:
        for game in games:
            if not game.strip():
                continue
            header, moves = game.split("\n\n", 1)
            output.write(restore(header, seconds) + "\n\n" + moves.rstrip() + "\n\n")


if __name__ == "__main__":
    main()
