#!/usr/bin/env python3
"""Collect reference-labelled traces from a Rustduck --features tmlog timed ladder extract."""

import argparse
import json
import random
import subprocess
from pathlib import Path


def send(engine, command):
    engine.stdin.write(command + "\n")
    engine.stdin.flush()


def read_until(engine, prefix):
    for line in engine.stdout:
        yield line.strip()
        if line.startswith(prefix):
            return
    raise RuntimeError(f"engine closed stdout before {prefix!r}")


def search(engine, position, nodes, only_move=None):
    send(engine, "ucinewgame")
    send(engine, f"position {position}")
    restriction = f" searchmoves {only_move}" if only_move else ""
    send(engine, f"go nodes {nodes}{restriction}")
    iterations = []
    for line in read_until(engine, "bestmove "):
        if line.startswith("info string tmlog "):
            depth, count, move, score, stable, share, runner_up = line.split()[3:]
            iterations.append({
                "depth": int(depth), "nodes": int(count), "move": move, "score": int(score),
                "stable": int(stable), "share": int(share), "runner_up": int(runner_up),
            })
    if not iterations:
        raise RuntimeError("search has no completed iterations; check the tmlog build and node limit")
    return iterations


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("engine", type=Path)
    parser.add_argument("positions", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--nodes", type=int, default=24_000, help="nominal node budget per position")
    parser.add_argument("--samples", type=int, default=120)
    parser.add_argument("--seed", type=int, default=2120)
    args = parser.parse_args()
    if args.nodes < 1000 or args.samples < 1:
        parser.error("require at least 1000 nodes and one sample")

    games = {}
    with args.positions.open() as source:
        for line in source:
            game, *row = line.rstrip("\n").split("\t")
            games.setdefault(game, []).append(row)
    rng = random.Random(args.seed)
    selected = rng.sample(list(games), min(args.samples, len(games)))
    if not selected:
        parser.error("no positions in the ladder extract")

    with subprocess.Popen(
        [args.engine.resolve()], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
    ) as engine, args.output.open("x") as output:
        try:
            send(engine, "uci")
            list(read_until(engine, "uciok"))
            send(engine, "setoption name Threads value 1")
            send(engine, "setoption name Hash value 16")
            send(engine, "isready")
            list(read_until(engine, "readyok"))
            for game in selected:
                opening, own, opponent, increment, ply, fen, position, moves_to_go = rng.choice(games[game])
                iterations = search(engine, position, 4 * args.nodes)
                candidates = {
                    it["move"] for it in iterations if it["nodes"] >= args.nodes // 8
                }
                if len(candidates) > 1:
                    # Search each candidate independently and keep the position history.
                    references = {
                        move: search(engine, position, 8 * args.nodes, only_move=move)[-1]["score"]
                        for move in sorted(candidates)
                    }
                else:
                    references = dict.fromkeys(candidates, 0)
                output.write(json.dumps({
                    "game": game, "opening": opening, "own_ms": int(own),
                    "opponent_ms": int(opponent), "inc_ms": int(increment),
                    "ply": int(ply), "fen": fen, "budget": args.nodes, "moves_to_go": int(moves_to_go),
                    "iterations": iterations, "reference_scores": references,
                }) + "\n")
                output.flush()
        finally:
            # Closing stdin unwinds the UCI process even if a trace failed.
            engine.stdin.close()


if __name__ == "__main__":
    main()
