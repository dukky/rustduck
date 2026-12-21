#!/usr/bin/env python3
"""Attach past timed moves to fixed-node traces and encode them for the offline fit."""

import argparse
import json
import math
import statistics
from pathlib import Path

PIECES = {"p": 1, "n": 2, "b": 3, "r": 4, "q": 5, "k": 6}


def decode(history):
    moves = []
    for entry in history.split():
        move, piece, side, spent, before, capture, check = entry.split(",")
        moves.append([move, piece, int(side), int(spent), int(before), int(capture), int(check)])
    return moves


def make_features(trace):
    """Encode only moves that were already played when this search started."""
    history = trace["move_history"]
    own_side = int(trace["fen"].split()[1] == "b")
    summary = []
    for side in (own_side, 1 - own_side):
        timed = [entry for entry in history if entry[2] == side and entry[3] >= 0]
        fractions = [math.log1p(20 * min(1, spent / max(1, before)))
                     for _, _, _, spent, before, _, _ in timed]
        recent = timed[-4:]
        summary.extend([
            math.log1p(len(timed)), fractions[-1] if fractions else 0.0,
            statistics.mean(fractions[-4:]) if fractions else 0.0,
            statistics.mean(fractions) if fractions else 0.0,
            statistics.pstdev(fractions) if fractions else 0.0,
            statistics.mean(entry[5] for entry in recent) if recent else 0.0,
            statistics.mean(entry[6] for entry in recent) if recent else 0.0,
            statistics.mean(entry[5] or entry[6] for entry in timed) if timed else 0.0,
        ])
    sequence = [0.0] * (10 * max(0, 8 - len(history)))
    for move, piece, side, spent, before, capture, check in history[-8:]:
        direction = 1 if side == 0 else -1
        sequence.extend([
            1.0, float(side == own_side), float(spent >= 0),
            math.log1p(20 * min(1, max(0, spent) / max(1, before))),
            PIECES[piece] / 6, (ord(move[2]) - ord(move[0])) / 7,
            direction * (int(move[3]) - int(move[1])) / 7,
            capture, check, float(len(move) == 5),
        ])
    return summary, sequence


def remaining_clock_features(trace):
    """Express the clocks relative to where each side started the timed game."""
    own_side = int(trace["fen"].split()[1] == "b")
    initial = {own_side: trace["own_ms"], 1 - own_side: trace["opponent_ms"]}
    for entry in reversed(trace["move_history"]):
        initial[entry[2]] = entry[4]
    own_start = max(1, initial[own_side])
    opponent_start = max(1, initial[1 - own_side])
    return (
        math.log(max(1, trace["own_ms"]) / own_start),
        math.log1p(20 * trace["inc_ms"] / own_start),
        math.log(max(1, trace["opponent_ms"]) / opponent_start),
    )


def join_key(opening, fen, ply, own, opponent):
    return opening, fen, int(ply), int(own), int(opponent)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("extracts", nargs="+", type=Path, help="TSV from tmextract --history")
    args = parser.parse_args()
    with args.traces.open() as source:
        traces = [json.loads(line) for line in source]
    targets = {
        join_key(row["opening"], row["fen"], row["ply"], row["own_ms"], row["opponent_ms"])
        for row in traces
    }
    histories = {}
    for path in args.extracts:
        with path.open() as source:
            for line in source:
                _, opening, own, opponent, _, ply, fen, _, _, history = line.rstrip("\n").split("\t")
                key = join_key(opening, fen, ply, own, opponent)
                if key not in targets:
                    continue
                if key in histories and histories[key] != history:
                    raise ValueError(f"ambiguous move history for {key}")
                histories[key] = history
    if missing := targets - histories.keys():
        raise ValueError(f"{len(missing)} traces have no matching PGN history: {next(iter(missing))}")
    with args.output.open("x") as output:
        for row in traces:
            key = join_key(row["opening"], row["fen"], row["ply"], row["own_ms"], row["opponent_ms"])
            history = decode(histories[key])
            if len(history) != row["ply"]:
                raise ValueError(f"history includes moves outside the search prefix for {key}")
            row["move_history"] = history
            output.write(json.dumps(row, separators=(",", ":")) + "\n")
    print(f"Attached pre-move history to {len(traces)} traces")


if __name__ == "__main__":
    main()
