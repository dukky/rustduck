"""Restore one skipped extension, requiring the same prefix up to the intervention."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys

binary, dataset, index, limit = sys.argv[1:]
index, limit = int(index), int(limit)
root = next(row["position"] for line in Path(dataset).read_text().splitlines()
            if (row := json.loads(line))["index"] == index)

def go(proc, mode, selection=None):
    cmd = f"setoption name Hash value 16\nucinewgame\nserepeat {mode}\n"
    if selection:
        cmd += f"serepeat {selection}\n"
    proc.stdin.write(cmd + f"position {root}\ngo nodes {limit}\n")
    proc.stdin.flush()
    drops = []
    for line in proc.stdout:
        if line.startswith("info string se-drop "):
            drops.append(line.split()[3:])
        elif line.startswith("bestmove "):
            return line.split()[1], drops
    raise RuntimeError("missing bestmove")

def process():
    return subprocess.Popen([binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

def close(proc):
    proc.communicate("quit\n", timeout=10)
    if proc.returncode:
        raise RuntimeError(f"engine exit {proc.returncode}")

proc = process()
try:
    baseline, _ = go(proc, 0)
    candidate, events = go(proc, 2, "trace 0")
    control, duplicate = go(proc, 2, "trace 0")
    assert (candidate, events) == (control, duplicate) and baseline != candidate
    print(json.dumps(dict(root=index, limit=limit, base=baseline, candidate=candidate, events=len(events))), flush=True)
finally:
    close(proc)

def replay_slice(chunk):
    proc = process()
    try:
        result = []
        for event in chunk:
            move, observed = go(proc, 2, f"restore {event[0]}")
            if observed != [event]:
                raise RuntimeError(f"prefix mismatch at {event}")
            result.append(dict(event=event, move=move))
        return result
    finally:
        close(proc)

with ThreadPoolExecutor(max_workers=3) as pool:
    for chunk in pool.map(replay_slice, (events[i:i+10] for i in range(0, len(events), 10))):
        for row in chunk:
            print(json.dumps(row), flush=True)
