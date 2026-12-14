"""Replay reduced depth-eight fail-lows individually with reduction disabled.

Run root_replay.py TRACED BOOK with the root-trace feature and a single
thread. Compare every preceding root event including node counts. Restrict
to the first aspiration attempt. A challenge is a score above alpha after
the full-depth search, including any required PV search.
"""
import csv
import hashlib
import subprocess
import sys
from pathlib import Path
from root_signal import search, SETUP


def replay(engine, position, events, writer, key):
    prior = {}
    start = 0
    for i, row in enumerate(events):
        if row[0] != "root-window":
            continue
        if int(row[1]) == 7 and row[4] == "done":
            prior = {r[2]: int(row[5]) - int(r[4]) for r in events[start:i]}
        if int(row[1]) == 8:
            if not prior:
                raise ValueError("missing previous scores")
            for j in range(start, i):
                move = events[j]
                if move[5] != "upper" or int(move[6]) == 0 or int(move[8]) != 0:
                    continue
                _, trace = search(engine, position, probe=f" rootprobe 8 {move[1]}")
                if trace[:j] != events[:j] or len(trace) != j + 2 or trace[j][:4] != move[:4]:
                    raise ValueError("different prefix or target")
                full = trace[j]
                if full[6] != "0" or trace[-1][4] != "stop":
                    raise ValueError("probe did not fire")
                writer.writerow([key, move[1], move[2], prior[move[2]], move[3], move[4],
                                 full[4], full[5], move[7], full[7]])
            return
        start = i + 1
    raise ValueError("did not reach depth eight")


def run(engine, book):
    print(SETUP, end="", file=engine.stdin, flush=True)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("fen_sha256 rank move gap alpha reduced full bound reduced_nodes full_nodes".split())
    positions = {" ".join(line.split()[:4]) for line in Path(book).read_text().splitlines()
                 if line.strip() and not line.startswith("#")}
    for fen in sorted(positions, key=lambda f: hashlib.sha256(("quiet14 " + f).encode()).digest())[:64]:
        start = fen + " 0 1"
        first, _ = search(engine, start)
        second, _ = search(engine, start + " moves " + first[0])
        target = start + " moves " + first[0] + " " + second[0]
        _, events = search(engine, target)
        replay(engine, target, events, writer, hashlib.sha256(fen.encode()).hexdigest())
        sys.stdout.flush()


if __name__ == "__main__":
    with subprocess.Popen([sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        run(proc, sys.argv[2])
        print("quit", file=proc.stdin, flush=True)
        if proc.wait(timeout=10):
            raise RuntimeError("engine exit failed")
