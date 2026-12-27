#!/usr/bin/env python3
"""Has an idea been tried before? Search the test history before building it.

Searches, case-insensitively, for any of the given words or regexes:
  - every branch the merge queue has tested (queue-state log.jsonl), with its
    mode, outcome, Elo, 95% interval and games, one line per result;
  - every OpenBench test (public API, 5 s timeout; --no-ob skips it) whose
    branch name or description matches; fixed-node tests are marked fixed N=nodes;
  - remote branch names (ideas built but never queued);
  - plan.md, docs/closed-ideas.md, the full plan of 27 Dec 2026, then docs/*.md
    and docs/archive/*.md (audits, notes), one line of context per hit; the
    60-hit limit starts after the first two files, which are always shown in full;
  - docs/claims-audit-2026-12-22.md: a hit that has an entry there says so.
Intervals are 95%. Queue results are logistic Elo from the log; OpenBench ones
are recomputed from the pentanomial (game pairs). Fixed-node wins have often
vanished in timed play: look at the time control before trusting a number.

    python3 scripts/tried.py ttcapture "tt.?capture" "capture hash"
    python3 scripts/tried.py --no-docs lmp

Run it before building any candidate; a hit is not a veto (a retest with a
stated reason is fine), but the earlier result must be in the new commit
message or plan note.
"""
import argparse
import glob
import json
import os
import re
import subprocess
import sys
import threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

AUDIT = "docs/claims-audit-2026-12-22.md"
OB_URL = os.environ.get("OB_URL", "https://openbench.duk.im")
OB_TIMEOUT = 5
SKIP = ("dispatched", "requeued", None)
SHORT_DOCS = ("plan.md", "docs/closed-ideas.md")          # every hit is shown
PLAN_FULL = "docs/archive/plan-full-2026-12-27.md"        # plan.md before it was cut; searched next
DOC_HITS = 60


def sh(*args):
    return subprocess.run(args, capture_output=True, text=True).stdout


def fmt_elo(elo, ci):
    if not isinstance(elo, (int, float)):
        return "-", ""
    iv = f"[{ci[0]:+.1f}, {ci[1]:+.1f}]" if ci and len(ci) == 2 else "[no interval logged]"
    return f"{elo:+.1f}", iv


def queue_rows(lines, pat):
    """Every finished result of matching branches, oldest first (none dropped)."""
    out = []
    for line in lines:
        try:
            r = json.loads(line)
        except ValueError:
            continue
        b = r.get("branch") or ""
        if not pat.search(b) or r.get("outcome") in SKIP:
            continue
        elo, iv = fmt_elo(r.get("elo"), r.get("elo_ci95"))
        out.append({"when": (r.get("logged_at") or "")[:10], "name": b, "mode": r.get("mode") or "",
                    "outcome": r.get("outcome") or "", "elo": elo, "iv": iv, "games": r.get("games") or "",
                    "extra": r.get("verdict") or r.get("reason") or ""})
    return sorted(out, key=lambda x: x["when"])


def ob_kind(t):
    tc = t.get("dev_time_control") or ""
    m = re.fullmatch(r"N=(\d+)", tc)
    return f"FIXED-NODE N={int(m.group(1)):,}" if m else f"timed {tc}"


def ob_hash(t):
    d, b = (re.search(r"Hash=(\d+)", t.get(k) or "") for k in ("dev_options", "base_options"))
    if not d and not b:
        return ""
    dh, bh = (m.group(1) if m else "default" for m in (d, b))
    return f"Hash={dh}" if dh == bh else f"Hash dev {dh} / base {bh}"


def ob_rows(infos, pat):
    """Matching OpenBench tests; matched on branch names and the description."""
    import ob_lane
    out = []
    for t in infos:
        if t.get("deleted") or not t.get("approved", True):
            continue
        text = " ".join(str(x) for x in (t["dev"]["name"], t["base"]["name"], t.get("info"), t.get("dev_options")))
        if not pat.search(text):
            continue
        mode = t.get("test_mode", "")
        if not t.get("finished"):
            status = "running"
        elif mode == "SPRT":
            status = "H1" if t.get("passed") else "H0" if t.get("failed") else "stopped"
        else:
            status = "finished"
        res = ob_lane.elo_ci(t["penta"]) if mode in ("SPRT", "GAMES") and t.get("penta") else None
        elo, iv = fmt_elo(res[0], res[1:]) if res else ("-", "")
        out.append({"when": (t.get("creation") or "")[:10], "name": f"ob#{t['id']} {t['dev']['name'][:24]}",
                    "mode": mode, "outcome": status, "elo": elo, "iv": iv, "games": t.get("games") or "",
                    "extra": " ".join(x for x in (ob_kind(t), ob_hash(t)) if x) + f" | {(t.get('info') or '')[:70]}"})
    return out


def fetch_ob(get=None, timeout=OB_TIMEOUT):
    """All OpenBench tests, or (None, why). `get(path)` returns text; injectable for tests."""
    import urllib.error
    import urllib.request

    def default_get(path):
        with urllib.request.urlopen(OB_URL + path, timeout=timeout) as resp:
            return resp.read().decode()
    get = get or default_get

    def one(i):
        try:
            return json.loads(get(f"/api/workload/{i}/info/"))["info"]
        except urllib.error.HTTPError:
            return None     # no such test
        except (KeyError, ValueError):
            return None
    try:
        top = max(int(x) for x in re.findall(r"/(?:test|tune|datagen)/(\d+)", get("/index/")))
        top += 20                                  # the index lists only recent tests; probe past it
        # plain threads: scripts/queue.py shadows the stdlib `queue` that thread pools import
        rows = [None] * top
        errs = []

        def work(k):
            try:
                for i in range(k, top, 12):
                    rows[i] = one(i + 1)
            except Exception as e:
                errs.append(e)
        ts = [threading.Thread(target=work, args=(k,)) for k in range(12)]
        for t in ts:
            t.start()
        for t in ts:
            t.join()
        if errs:
            raise errs[0]
    except Exception as e:
        return None, f"{type(e).__name__}: {e}"
    return [r for r in rows if r], None


def audit_entries(pat, names, path=AUDIT):
    """Claims-audit table rows that match the terms: (claim, verdict, line, mentions-a-name)."""
    try:
        lines = open(path, encoding="utf-8").read().splitlines()
    except OSError:
        return []
    out = []
    for i, line in enumerate(lines, 1):
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if not line.startswith("|") or len(cells) < 5 or cells[0] == "Claim" or set(cells[0]) <= set("-"):
            continue
        if pat.search(line):
            out.append((cells[0], cells[2], i, any(n and n in line for n in names)))
    return out


def doc_files():
    """Files to search, most useful first, each once."""
    files = [*SHORT_DOCS, PLAN_FULL, *sorted(glob.glob("docs/*.md")), *sorted(glob.glob("docs/archive/*.md"))]
    return list(dict.fromkeys(files))


def doc_hits(pat, files, width=200, limit=DOC_HITS):
    """(lines to print, cut short?): one hit per matching line; SHORT_DOCS do not use up the limit."""
    out, n = [], 0
    for f in files:
        try:
            text = open(f, encoding="utf-8").read()
        except OSError:
            continue
        for i, line in enumerate(text.splitlines(), 1):
            m = pat.search(line)
            if not m:
                continue
            lo = max(0, m.start() - width // 2)
            out.append(f"{f}:{i}: ...{line[lo:lo + width]}...")
            n += f not in SHORT_DOCS
            if n >= limit:
                return out, True
    return out, False


def print_rows(rows):
    for r in rows:
        print(f"  {r['when']}  {r['name']:34s} {r['mode']:9s} {r['outcome']:9s} {r['elo']:>6s} {r['iv']:<18s} "
              f"{str(r['games']):>6s}  {r['extra']}".rstrip())


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("terms", nargs="+", help="words or regexes (any may match)")
    ap.add_argument("--no-docs", action="store_true", help="only the queue log, OpenBench and branch names")
    ap.add_argument("--no-ob", action="store_true", help="skip the OpenBench server")
    ap.add_argument("--width", type=int, default=200, help="characters of doc context per hit")
    a = ap.parse_args()
    pat = re.compile("|".join(f"(?:{t})" for t in a.terms), re.I)

    sh("git", "fetch", "-q", "origin", "queue-state")
    qrows = queue_rows(sh("git", "show", "origin/queue-state:log.jsonl").splitlines(), pat)
    print("== queue results (all of them; Elo logistic, 95% interval)")
    print_rows(qrows)
    if not qrows:
        print("  (none)")

    orows = []
    if not a.no_ob:
        print("== OpenBench tests (public API; Elo from game pairs, 95% interval; GAMES tests have no verdict)")
        infos, why = fetch_ob()
        if infos is None:
            print(f"  OpenBench NOT searched: {OB_URL} unreachable ({why}). Results there are missing from this answer;"
                  " retry or use --no-ob to silence.")
        else:
            orows = ob_rows(infos, pat)
            print_rows(orows)
            if not orows:
                print("  (none)")

    names = {r["name"] for r in qrows} | {r["name"].split(" ", 1)[1].strip() for r in orows}
    audit = audit_entries(pat, names)
    if audit:
        print(f"== {AUDIT} has an entry (verdict is the audit's; read the row before relying on the old claim)")
        for claim, verdict, i, named in audit:
            print(f"  line {i}: {verdict.upper()}: {claim[:110]}" + ("  [names a branch above]" if named else ""))

    print("== remote branches")
    bnames = [x.strip().removeprefix("origin/") for x in sh("git", "branch", "-r").splitlines()]
    hits = [n for n in bnames if pat.search(n)]
    print("  " + (", ".join(hits) if hits else "(none)"))

    if a.no_docs:
        return
    print("== plan.md and docs")
    hits, cut = doc_hits(pat, doc_files(), a.width)
    for h in hits:
        print(f"  {h}")
    if cut:
        print("  (more hits; narrow the terms)")
    if not hits:
        print("  (none)")


if __name__ == "__main__":
    sys.exit(main())
