"""Measure root signals on a matched warm and cold opening sample.

Run root_signal.py CHAMPION TRACED BOOK. Build TRACED with --features
root-trace. Both binaries must have the same search. Output one JSON
record per opening per condition. No timings or strength estimates.
"""
import hashlib
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

SETUP = "setoption name Hash value 16\nsetoption name Threads value 1\nsetoption name OwnBook value false\n"


def search(engine, position, fresh=True, probe=""):
    cmd = ("ucinewgame\n" if fresh else "") + f"position fen {position}\ngo nodes 200000{probe}"
    print(cmd, file=engine.stdin, flush=True)
    events, depths = [], []
    for line in engine.stdout:
        w = line.split()
        if w[:2] == ["info", "depth"]:
            depths.append((w[2], w[4], w[5], w[w.index("nodes")+1], w[w.index("pv")+1]))
        elif w[:2] == ["info", "string"] and w[2:3] in (["root-window"], ["root-move"]):
            events.append(w[2:])
        elif w[:1] == ["bestmove"]:
            return (w[1], depths), events
    raise RuntimeError("engine exited before bestmove")


def analyse(events, depths):
    metrics = Counter()
    prior, moves = {}, []
    first, previous_best = True, None
    completed = 0
    for event in events:
        if event[0] == "root-move":
            moves.append(event[1:])
            continue
        _, depth, alpha, beta, status, score = event
        metrics[status] += 1
        for rank, move, _, value, bound, reduction, nodes, verify, pv in moves:
            metrics["nodes"] += int(nodes)
            if not first:
                metrics["retry_nodes"] += int(nodes)
            if status == "stop":
                metrics["partial_nodes"] += int(nodes)
            # Use each depth once. Exclude the interrupted move itself.
            if not first or not int(reduction) or bound == "stop":
                continue
            prior_score, prior_bound = prior[move]
            near = previous_best - prior_score <= 30
            band = "5-8" if int(rank) <= 8 else "9+"
            group = "near" if near else "far"
            for prefix in (group, group + "_" + band):
                metrics[prefix] += 1
                metrics[prefix + "_prior_" + prior_bound] += 1
                metrics[prefix + "_verified"] += int(int(verify) > 0)
                metrics[prefix + "_raised"] += int(bound in ("lower", "exact"))
                metrics[prefix + "_nodes"] += int(nodes)
        if status == "done":
            prior = {r[1]: (int(r[3]), r[4]) for r in moves}
            previous_best = int(score)
            if (depth, metrics["nodes"]) != (depths[completed][0], int(depths[completed][3])):
                raise ValueError("trace node counts differ from UCI")
            completed += 1
        first = status == "done"
        moves = []
    if moves or not completed or completed != len(depths):
        raise ValueError("incomplete trace")
    return dict(metrics)


def run(base, trace, book):
    positions = {" ".join(line.split()[:4]) for line in Path(book).read_text().splitlines()
                 if line.strip() and not line.startswith("#")}
    if len(positions) < 64:
        raise ValueError("need at least 64 different openings")
    for engine in (base, trace):
        print(SETUP, end="", file=engine.stdin, flush=True)
    for fen in sorted(positions, key=lambda f: hashlib.sha256(("quiet14 " + f).encode()).digest())[:64]:
        start = fen + " 0 1"
        first, _ = search(base, start)
        second, _ = search(base, start + " moves " + first[0])
        target = start + " moves " + first[0] + " " + second[0]
        for mode in ("cold", "warm"):
            if mode == "warm":
                if search(base, start)[0] != first or search(trace, start)[0] != first:
                    raise ValueError("warmup mismatch")
            expected, _ = search(base, target, mode == "cold")
            actual, events = search(trace, target, mode == "cold")
            if actual != expected:
                raise ValueError("trace changed search")
            data = analyse(events, actual[1])
            print(json.dumps(dict(mode=mode, fen_sha256=hashlib.sha256(fen.encode()).hexdigest(),
                                  best=actual[0], **data)), flush=True)


if __name__ == "__main__":
    _, champion, traced, openings = sys.argv
    opts = dict(stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    with subprocess.Popen([champion], **opts) as base, subprocess.Popen([traced], **opts) as trace:
        run(base, trace, openings)
        for engine in (base, trace):
            print("quit", file=engine.stdin, flush=True)
            if engine.wait(timeout=10):
                raise RuntimeError("engine exit failed")
