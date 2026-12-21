#!/usr/bin/env python3
"""Join exact fastchess UCI clocks and live Rustduck iterations to PGN-replayed FENs."""

import argparse
import hashlib
import json
import re
from collections import defaultdict
from pathlib import Path


ENGINE_LINE = re.compile(r"^\[Engine\]\s+\[[^]]+\]\s+<\s*(\S+)\s*>\s+(\S+)\s+(<---|--->) (.*)$")


def position_key(position):
    return position.rstrip().removesuffix(" moves")


def boards_from_tsv(path):
    boards = {}
    with path.open() as source:
        for line in source:
            _, opening, own, opponent, _, _, fen, position, _ = line.rstrip().split("\t")
            position = position_key(position)
            group, known_fen, clocks = boards.setdefault(position, (opening, fen, set()))
            if group != opening or known_fen != fen:
                raise ValueError(f"conflicting PGN replay for {position}")
            clocks.add((int(own), int(opponent)))
    return boards


def parse_turns(path, arm):
    positions = {}
    active = {}
    with path.open() as source:
        for line in source:
            match = ENGINE_LINE.match(line)
            if not match:
                continue
            thread, player, direction, payload = match.groups()
            key = (thread, player)
            if direction == "<---" and payload.startswith("position "):
                positions[key] = payload[9:]
            elif direction == "<---" and payload.startswith("go "):
                position = positions.pop(key)
                _, _, move_text = position.partition(" moves ")
                ply = len(move_text.split())
                start_side = position.split()[2] if position.startswith("fen ") else "w"
                white = (start_side == "w") == (ply % 2 == 0)
                values = payload.split()[1:]
                clocks = {k: int(v) for k, v in zip(values[::2], values[1::2])}
                active[key] = {
                    "arm": arm, "player": player, "side": "white" if white else "black",
                    "position": position, "ply": ply,
                    "own_ms": clocks["wtime" if white else "btime"],
                    "opponent_ms": clocks["btime" if white else "wtime"],
                    "inc_ms": clocks.get("winc" if white else "binc", 0),
                    "opponent_inc_ms": clocks.get("binc" if white else "winc", 0),
                    "moves_to_go": clocks.get("movestogo", 0), "iterations": [],
                }
            elif direction == "--->" and payload.startswith("info string tmlog ") and key in active:
                depth, nodes, move, score, stable, share, runner_up = payload.split()[3:]
                active[key]["iterations"].append({
                    "depth": int(depth), "nodes": int(nodes), "move": move, "score": int(score),
                    "stable": int(stable), "share": int(share), "runner_up": int(runner_up),
                })
            elif direction == "--->" and payload.startswith("bestmove ") and key in active:
                turn = active.pop(key)
                turn["bestmove"] = payload.split()[1]
                yield turn


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("log", type=Path)
    parser.add_argument("pgn_positions", type=Path, help="TSV from tmextract --all")
    parser.add_argument("output", type=Path)
    parser.add_argument("--arm", required=True)
    parser.add_argument("--player-a", default="rustduck-a")
    args = parser.parse_args()
    boards = boards_from_tsv(args.pgn_positions)
    games = defaultdict(list)
    counts = defaultdict(int)
    with args.output.open("x") as out:
        for turn in parse_turns(args.log, args.arm):
            counts["uci_turns"] += 1
            row = boards.get(turn["position"])
            if row is None or not turn["iterations"]:
                counts["unmatched_or_terminal"] += 1
                continue
            opening, fen, recorded = row
            opening_id = hashlib.sha256(opening.encode()).hexdigest()[:16]
            a_white = (turn["player"] == args.player_a) == (turn["side"] == "white")
            game = f"{args.arm}:{opening_id}:{'white' if a_white else 'black'}"
            turn.update(game=game, opening=opening, fen=fen)
            counts["saved"] += 1
            if (turn["own_ms"], turn["opponent_ms"]) not in recorded:
                counts["pgn_clock_disagreements"] += 1
            games[game].append(turn["ply"])
            print(json.dumps(turn, separators=(",", ":")), file=out)
    if not games:
        parser.error("no matched turns")
    for game, plies in games.items():
        if len(set(plies)) != len(plies):
            raise ValueError(f"duplicate turn in game {game}")
    print(json.dumps({**counts, "games": len(games)}, sort_keys=True))


if __name__ == "__main__":
    main()
