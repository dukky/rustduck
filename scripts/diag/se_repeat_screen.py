"""Paired fixed-depth work and fixed-node root screens for repeat singular extensions."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("engine")
parser.add_argument("judge")
parser.add_argument("directory", type=Path)
parser.add_argument("suite", choices=("dev", "holdout", "tactical", "failures"))
parser.add_argument("stage", choices=("cost", "strength"))
parser.add_argument("modes", nargs="+", type=int)
args = parser.parse_args()

def read_until(proc, prefix):
    for line in proc.stdout:
        if line.startswith(prefix):
            return line.strip()
    raise RuntimeError(f"engine closed before {prefix}")

class Engine:
    def __init__(self, binary):
        self.proc = subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.send("setoption name Hash value 16\nsetoption name Threads value 1\nisready")
        read_until(self.proc, "readyok")

    def send(self, cmd):
        self.proc.stdin.write(cmd + "\n")
        self.proc.stdin.flush()

    def go(self, position, limit, mode=None, only=None):
        self.send("ucinewgame")
        if mode is not None:
            self.send(f"serepeat {mode}")
        self.send(f"position {position}\ngo {limit}" + (f" searchmoves {only}" if only else ""))
        decision = {}
        for line in self.proc.stdout:
            f = line.split()
            if f[:2] == ["info", "depth"] and "score" in f and "nodes" in f and "pv" in f:
                depth, at, ni, pi = int(f[2]), f.index("score"), f.index("nodes"), f.index("pv")
                decision = dict(depth=depth, nodes=int(f[ni + 1]), score=[f[at + 1], int(f[at + 2])], pv=f[pi + 1:])
            elif f[:1] == ["bestmove"]:
                if not decision or f[1] == "0000":
                    raise RuntimeError(f"no completed search at {position!r}")
                decision["move"] = f[1]
                if mode is not None:
                    self.send("serepeat report")
                    decision["counts"] = json.loads(read_until(self.proc, "info string se-repeat counts ").split("counts ")[1])
                return decision
        raise RuntimeError("search exited early")

    def close(self):
        if self.proc.poll() is None:
            self.send("quit")
        if self.proc.wait(timeout=10):
            raise RuntimeError(f"nonzero exit: {self.proc.args[0]}")

def compare(root):
    position = root["position"]
    engine = Engine(args.engine)
    judge = None
    try:
        limits = ["depth 15"] if args.stage == "cost" else ["nodes 250000", "nodes 750000"]
        decisions = {limit: {mode: engine.go(position, limit, mode=mode) for mode in args.modes} for limit in limits}
        ratings = {}
        if args.stage == "strength":
            moves = {decision["move"] for by_mode in decisions.values() if len({d["move"] for d in by_mode.values()}) > 1
                     for decision in by_mode.values()}
            if moves:
                judge = Engine(args.judge)
                ratings = {move: [judge.go(position, f"nodes {budget}", only=move)["score"]
                                  for budget in (400000, 1200000)] for move in sorted(moves)}
        return dict(index=root["index"], position=position, decisions=decisions, ratings=ratings)
    finally:
        engine.close()
        if judge:
            judge.close()

file = "root-calibration-tactical.jsonl" if args.suite in ("tactical", "failures") else "root-calibration.jsonl"
roots = [json.loads(line) for line in (args.directory / file).read_text().splitlines()]
if args.suite == "dev":
    roots = roots[:24]
elif args.suite == "holdout":
    roots = roots[24:]
elif args.suite == "failures":
    roots = [r for r in roots if r["index"] in (0, 4, 20, 27)]
with ThreadPoolExecutor(max_workers=2) as pool:
    for result in pool.map(compare, roots):
        print(json.dumps(result), flush=True)
