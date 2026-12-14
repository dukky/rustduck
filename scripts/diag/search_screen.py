"""Run a bounded 200k-node pilot with five prebuilt feature binaries.

Run from scratch containing base.exe, control.exe, child.exe, late.exe,
history.exe and swing.exe. Use a new result directory for each run.
Each arm plays both colours of the same 1,000 seeded openings. Results
guide candidate selection only. No queue mutations or automatic retries.
"""
import argparse
import csv
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import subprocess
import time

ARMS = ("control", "child", "history", "late", "swing")
PAIRS = 1000
SEED = 1412267


def digest(path):
    with path.open("rb") as stream:
        h = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(block)
        return h.hexdigest()


def validate(folder, arm):
    log = (folder / "match.log").read_text(errors="replace")
    if "Finished match" not in log:
        raise ValueError(f"{arm}: missing match completion")
    records = {}
    for game in (folder / "games.pgn").read_text().split('[Event "')[1:]:
        tags = dict(re.findall(r'^\[(\w+) "(.*)"\]$', game, re.M))
        if tags["Termination"] not in ("normal", "adjudication"):
            raise ValueError(f"{arm}: {tags['Termination']}")
        if {tags["White"], tags["Black"]} != {arm, "base"}:
            raise ValueError(f"{arm}: wrong participants")
        white = tags["White"] == arm
        key = (int(tags["Round"]), white)
        if key in records:
            raise ValueError(f"{arm}: duplicate game {key}")
        score = {"1-0": 2, "1/2-1/2": 1, "0-1": 0}[tags["Result"]]
        records[key] = (hashlib.sha256(tags["FEN"].encode()).hexdigest(),
                        score if white else 2 - score)
    if len(records) != 2 * PAIRS:
        raise ValueError(f"{arm}: only {len(records)} games")
    return records


def summarise(folder):
    results = {arm: validate(folder / arm, arm) for arm in ARMS}
    rows = []
    for i in range(1, PAIRS + 1):
        pairs = [results[arm][i, white] for arm in ARMS for white in (True, False)]
        if len({fen for fen, _ in pairs}) != 1:
            raise ValueError(f"mismatched opening in pair {i}")
        rows.append([i, pairs[0][0], *(score for _, score in pairs)])
    with (folder / "paired.csv").open("w", newline="") as stream:
        writer = csv.writer(stream)
        writer.writerow(["round", "fen_sha256", *(f"{arm}_{c}" for arm in ARMS
                                                for c in ("white", "black"))])
        writer.writerows(rows)
    for arm in ARMS:
        log = (folder / arm / "match.log").read_text()
        print(arm, *[line for line in log.splitlines()
                     if line.startswith(("Elo:", "Games:", "Ptnml("))][-3:], flush=True)
    print("Checked all pairs. Unique opening FENs:", len({r[1] for r in rows}), flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("fastchess", type=Path)
    ap.add_argument("book", type=Path)
    ap.add_argument("out", type=Path)
    ap.add_argument("--until", required=True, help="UTC deadline with timezone")
    args = ap.parse_args()
    end = datetime.fromisoformat(args.until)
    if end.tzinfo is None:
        ap.error("deadline must include a timezone")
    deadline = end.timestamp()
    if not 60 < deadline - time.time() <= 7 * 3600:
        ap.error("deadline must be between one minute and seven hours away")
    fastchess, book = args.fastchess.resolve(), args.book.resolve()
    bins = {n: Path(f"{n}.exe").resolve() for n in ("base", *ARMS)}
    hashes = {p.name: digest(p) for p in [fastchess, book, *bins.values()]}
    if len(set(hashes.values())) != len(hashes):
        raise ValueError("unexpected identical binaries or inputs")
    args.out.mkdir(exist_ok=False)
    (args.out / "inputs.json").write_text(json.dumps({
        "sha256": hashes, "start": datetime.now(timezone.utc).isoformat(),
        "deadline": args.until, "seed": SEED, "pairs": PAIRS,
    }, indent=2))
    procs = {}
    try:
        for arm in ARMS:
            folder = args.out / arm
            folder.mkdir()
            # timeout owns a process group containing fastchess and its engines.
            seconds = int(deadline - time.time()) - 15
            if seconds <= 0:
                raise TimeoutError("no remaining CPU allocation")
            cmd = ["timeout", "-k", "5", str(seconds), str(fastchess),
                   "-engine", f"cmd={bins[arm]}", f"name={arm}",
                   "-engine", f"cmd={bins['base']}", "name=base",
                   "-each", "proto=uci", "nodes=200000", "option.Hash=16",
                   "option.Threads=1", "option.OwnBook=false",
                   "-rounds", str(PAIRS), "-repeat", "-concurrency", "2",
                   "-openings", f"file={book}", "format=epd", "order=random",
                   "-srand", str(SEED), "-draw", "movenumber=40", "movecount=8",
                   "score=10", "-resign", "movecount=3", "score=600",
                   "-ratinginterval", "0", "-pgnout", "file=games.pgn"]
            with (folder / "match.log").open("w") as log:
                procs[arm] = subprocess.Popen(cmd, cwd=folder, stdout=log,
                                              stderr=subprocess.STDOUT)
        statuses = {arm: proc.wait() for arm, proc in procs.items()}
        print("Exit codes", statuses, flush=True)
        if any(statuses.values()):
            raise SystemExit("Incomplete run. Do not use as a completed screen.")
        summarise(args.out)
    finally:
        for proc in procs.values():
            if proc.poll() is None:
                proc.terminate()
        for proc in procs.values():
            proc.wait()


if __name__ == "__main__":
    main()
