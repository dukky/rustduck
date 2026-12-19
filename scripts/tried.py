#!/usr/bin/env python3
"""Has an idea been tried before? Search the test history before building it.

Searches, case-insensitively, for any of the given words or regexes:
  - every branch the merge queue has tested (queue-state log.jsonl), with its
    mode, outcome, Elo and games;
  - remote branch names (ideas built but never queued);
  - plan.md, docs/*.md and docs/archive/*.md (closed lists, audits, notes),
    one line of context per hit.

    python3 scripts/tried.py ttcapture "tt.?capture" "capture hash"
    python3 scripts/tried.py --no-docs lmp

Run it before building any candidate; a hit is not a veto (a retest with a
stated reason is fine), but the earlier result must be in the new commit
message or plan note.
"""
import argparse
import glob
import json
import re
import subprocess
import sys


def sh(*args):
    return subprocess.run(args, capture_output=True, text=True).stdout


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("terms", nargs="+", help="words or regexes (any may match)")
    ap.add_argument("--no-docs", action="store_true", help="only the queue log and branch names")
    ap.add_argument("--width", type=int, default=200, help="characters of doc context per hit")
    a = ap.parse_args()
    pat = re.compile("|".join(f"(?:{t})" for t in a.terms), re.I)

    sh("git", "fetch", "-q", "origin", "queue-state")
    print("== queue results")
    seen = {}
    for line in sh("git", "show", "origin/queue-state:log.jsonl").splitlines():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        b = r.get("branch") or ""
        if not pat.search(b) or r.get("outcome") in ("dispatched", "requeued", None):
            continue
        elo = r.get("elo")
        key = (b, r.get("mode"), r.get("outcome"))
        seen[key] = (f"{elo:+.1f}" if isinstance(elo, (int, float)) else "-", r.get("games"), (r.get("logged_at") or "")[:10])
    for (b, mode, out), (elo, games, when) in seen.items():
        print(f"  {when}  {b:32s} {mode or '':8s} {out:12s} {elo:>6s}  {games or ''}")
    if not seen:
        print("  (none)")

    print("== remote branches")
    names = [x.strip().removeprefix("origin/") for x in sh("git", "branch", "-r").splitlines()]
    hits = [n for n in names if pat.search(n)]
    print("  " + (", ".join(hits) if hits else "(none)"))

    if a.no_docs:
        return
    print("== plan.md and docs")
    files = ["plan.md"] + sorted(glob.glob("docs/*.md")) + sorted(glob.glob("docs/archive/*.md"))
    n = 0
    for f in files:
        try:
            text = open(f, encoding="utf-8").read()
        except OSError:
            continue
        for i, line in enumerate(text.splitlines(), 1):
            for m in pat.finditer(line):
                lo = max(0, m.start() - a.width // 2)
                print(f"  {f}:{i}: ...{line[lo:lo + a.width]}...")
                n += 1
                break
            if n >= 60:
                print("  (more hits; narrow the terms)")
                return
    if n == 0:
        print("  (none)")


if __name__ == "__main__":
    sys.exit(main())
