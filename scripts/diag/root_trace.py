"""Decode single-thread UCI output from cargo build --release --features root-trace.

Pipe stdout into python3 scripts/diag/root_trace.py. CSV goes to stdout, one
summary per go to stderr. Use fixed nodes or depth only. For a warm sample
replay the game's position/go sequence. For a cold control restart the engine
and issue the same final position command including moves, preserving history.
Rank is search order. The prior score comes from the last completed depth's
successful window. An upper bound inside 30 cp cannot establish closeness.
verify and pv are disjoint subsets of nodes. retry_nodes counts every window
after the first at each depth, including interrupted retries.
"""
import csv
import json
import sys
from collections import Counter


def decode(lines, out, summaries):
    writer = csv.writer(out)
    writer.writerow("go depth attempt status alpha beta rank move move_alpha score bound "
                    "reduction nodes verify pv prior_rank prior_score prior_bound prior_gap".split())
    game = 1
    prior, moves, counts = {}, [], Counter()
    attempt = 1
    best = None
    for line in lines:
        w = line.split()
        if w[:3] == ["info", "string", "root-move"]:
            rank, move, alpha, score, bound, reduction, nodes, verify, pv = w[3:]
            if int(rank) != len(moves) + 1 or int(verify) + int(pv) > int(nodes):
                raise ValueError(f"invalid move accounting in {line}")
            moves.append((rank, move, alpha, score, bound, reduction, nodes, verify, pv))
        elif w[:3] == ["info", "string", "root-window"]:
            depth, alpha, beta, status, result = w[3:]
            counts["windows"] += 1
            counts[status] += 1
            for row in moves:
                rank, move, _, score, bound, reduction, nodes, verify, pv = row
                prev = prior.get(move)
                gap = best - int(prev[3]) if prev else None
                writer.writerow([game, depth, attempt, status, alpha, beta, *row,
                                 prev[0] if prev else None, prev[3] if prev else None,
                                 prev[4] if prev else None, gap])
                counts["nodes"] += int(nodes)
                counts["research_nodes"] += int(verify) + int(pv)
                if attempt > 1:
                    counts["retry_nodes"] += int(nodes)
                if status == "stop":
                    counts["partial_nodes"] += int(nodes)
                if int(reduction) and prev and gap <= 30:
                    counts["close_" + prev[4]] += 1
            if status == "done":
                prior = {row[1]: row for row in moves}
                best = int(result)
                attempt = 1
            else:
                attempt += 1
            moves = []
        elif w[:2] == ["info", "depth"] and "nodes" in w:
            if counts["nodes"] != int(w[w.index("nodes") + 1]):
                raise ValueError(f"trace disagrees with completed depth in {line}")
        elif w[:1] == ["bestmove"]:
            if moves or not counts["windows"]:
                raise ValueError("missing root window, check root-trace build and Threads=1")
            print(json.dumps(dict(counts, go=game, bestmove=w[1])), file=summaries)
            game += 1
            prior, moves, counts = {}, [], Counter()
            best = None
            attempt = 1
    if moves or counts or game == 1:
        raise ValueError("missing bestmove or empty trace")


if __name__ == "__main__":
    decode(sys.stdin, sys.stdout, sys.stderr)
