#!/usr/bin/env python3
"""Compare UCI iteration traces on a single Linux core with fresh game state."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import selectors
import subprocess
import time


def sample(path, cohort, count=None):
    lines = path.read_text().splitlines()
    fens = {}
    for line in lines:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        fields = line.split()
        key = " ".join(fields[:4])
        counters = fields[4:6]
        fen = key + " " + (" ".join(counters) if len(counters) == 2 and all(
            field.isdecimal() for field in counters
        ) else "0 1")
        fens.setdefault(key, fen)
    keys = sorted(fens, key=lambda key: hashlib.sha256(f"clover-gap14 {cohort} {key}".encode()).digest())
    return [(f"{cohort}-{i:02}", cohort, fens[key]) for i, key in enumerate(keys[:count], 1)]


class Engine:
    def __init__(self, executable):
        self.process = subprocess.Popen([executable], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.reader = selectors.DefaultSelector()
        self.reader.register(self.process.stdout, selectors.EVENT_READ)
        self.pending = bytearray()

    def send(self, commands):
        self.process.stdin.write((commands + "\n").encode())
        self.process.stdin.flush()

    def until(self, target, seconds=35):
        end = time.monotonic() + seconds
        while True:
            if b"\n" in self.pending:
                line, _, self.pending = self.pending.partition(b"\n")
                line = line.decode().strip()
                yield line
                if line.startswith(target):
                    return
            else:
                budget = end - time.monotonic()
                if budget <= 0 or not self.reader.select(budget):
                    raise RuntimeError(f"timed out waiting for {target}")
                data = os.read(self.process.stdout.fileno(), 65536)
                if not data:
                    raise RuntimeError(f"engine exited before {target}")
                self.pending.extend(data)

    def start(self, hash_mb):
        self.send("uci")
        ident = [line for line in self.until("uciok") if line.startswith("id ")]
        self.send(f"setoption name Threads value 1\nsetoption name Hash value {hash_mb}\nisready")
        list(self.until("readyok"))
        return ident

    def search(self, fen, limit):
        self.send(f"ucinewgame\nisready")
        list(self.until("readyok"))
        self.send(f"position fen {fen}\ngo {limit}")
        start = time.monotonic()
        depths = {}
        trace = []
        best = None
        for line in self.until("bestmove "):
            if line.startswith("info string gap "):
                trace.append(line.split()[3:])
            elif line.startswith("bestmove "):
                best = line.split()[1]
            elif line.startswith("info ") and " pv " in line and "bound" not in line:
                depth = re.search(r"\bdepth (\d+)", line)
                nodes = re.search(r"\bnodes (\d+)", line)
                ms = re.search(r"\btime (\d+)", line)
                score = re.search(r"\bscore (cp|mate) (-?\d+)", line)
                if depth and nodes and ms and score:
                    depths[int(depth[1])] = [
                        int(nodes[1]), int(ms[1]), line.split(" pv ", 1)[1].split()[0],
                        score[1], int(score[2]),
                    ]
        return {"iters": depths, "trace": trace, "best": best, "wall_ms": (time.monotonic() - start) * 1000}

    def close(self):
        try:
            self.send("quit")
            self.process.wait(timeout=2)
        except (BrokenPipeError, subprocess.TimeoutExpired):
            self.process.kill()
            self.process.wait()
        finally:
            self.reader.close()
            self.process.stdout.close()
            self.process.stdin.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", required=True)
    parser.add_argument("--other", required=True)
    parser.add_argument("--book", type=Path, required=True)
    parser.add_argument("--middlegames", type=Path, required=True)
    parser.add_argument("--misses", type=Path, required=True)
    parser.add_argument("--limit", default="nodes 1600000")
    parser.add_argument("--count", type=int, default=48)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--hash", type=int, default=64)
    args = parser.parse_args()
    positions = (
        sample(args.book, "opening", args.count)
        + sample(args.middlegames, "middle", args.count)
        + sample(args.misses, "miss")
    )
    engines = {"base": Engine(args.base), "other": Engine(args.other)}
    try:
        for key, engine in engines.items():
            print(key, engine.start(args.hash), flush=True)
        with args.output.open("x") as output:
            for i, (name, cohort, fen) in enumerate(positions):
                order = ("base", "other") if i % 2 == 0 else ("other", "base")
                result = {key: engines[key].search(fen, args.limit) for key in order}
                print(json.dumps(dict(name=name, cohort=cohort, fen=fen, **result)), file=output, flush=True)
                if (i + 1) % 16 == 0 or i + 1 == len(positions):
                    print(name, i + 1, len(positions), flush=True)
    finally:
        for engine in engines.values():
            engine.close()


if __name__ == "__main__":
    main()
