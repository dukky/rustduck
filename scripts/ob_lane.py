#!/usr/bin/env python3
"""OpenBench lane: create a standard test, or read a finished one back as a log row.

  new <branch> [--kind screen|gate|nonreg] [--base main]
        resolve both sides to pushed SHAs, check them, and print the exact form.
        Dry run by default; --submit sends it (needs OB_USER and OB_PASSWORD).
  verdict <test id>
        read the public API, check the test against the standard settings, and
        print one JSON line for the audit log. Changes nothing.

OpenBench SPRT bounds are NORMALISED Elo, the queue's are logistic. On our UHO
10+0.1 games 1 logistic Elo is about 1.9 nElo, so [0, 10] here is about the
queue's [0, 5]. Never copy the queue's numbers across.
A pass here nominates a branch; it never merges one (docs/openbench-lane-trial.md).
"""
import argparse
import http.cookiejar
import json
import math
import os
import re
import subprocess
import sys
import urllib.parse
import urllib.request

URL = os.environ.get("OB_URL", "https://openbench.duk.im")
REPO = "https://github.com/dukky/rustduck"
ENGINE_PATHS = ("src", "net/nnue.bin", "net/rel.bin", "Cargo.toml", "Cargo.lock", "build.rs")
MAX_ACTIVE = 4          # unfinished tests allowed at once, tunes included
# kind: (nElo bounds, alpha, beta)
KINDS = {
    "screen": ((0.0, 10.0), 0.10, 0.10),
    "gate": ((0.0, 10.0), 0.05, 0.05),
    "nonreg": ((-10.0, 0.0), 0.05, 0.05),
}
STANDARD = {
    "book_name": "UHO_Lichess_4852_v1.epd",
    "win_adj": "movecount=3 score=600",                 # as sprt.yml
    "draw_adj": "movenumber=40 movecount=8 score=10",   # as sprt.yml
    "syzygy_wdl": "DISABLED",
    "syzygy_adj": "DISABLED",
    "scale_method": "BASE",
    "scale_nps": 490000,
    "priority": 0,          # one level for everything: higher levels starve lower ones
    "throughput": 1000,     # equal weights: a light test starves once tests >= machines
    "dev_options": "Threads=1 Hash=256",
    "base_options": "Threads=1 Hash=256",
}
TC = "10.0+0.1"
PAIR_SCORES = (0.0, 0.25, 0.5, 0.75, 1.0)
BENCH_RE = re.compile(r"^Bench:\s*(\d+)\s*$", re.MULTILINE)


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout.strip()


def pushed(ref):
    """SHA of a branch on origin, or of a full SHA given as is."""
    name = ref if re.fullmatch(r"[0-9a-f]{40}", ref) else f"origin/{ref}"
    return git("rev-parse", "--verify", f"{name}^{{commit}}")


def side(sha):
    """(sha, bench); the bench is the newest trailer in the commit's history."""
    for body in git("log", "-z", "--format=%B", sha).split("\0"):
        found = BENCH_RE.findall(body)
        if found:
            return sha, int(found[-1])
    raise SystemExit(f"{sha}: no Bench trailer in its history")


def build_form(kind, dev, base, info, haswell_only=False):
    """The /test/new/ form for dev=(sha, bench) against base=(sha, bench)."""
    (lo, hi), alpha, beta = KINDS[kind]
    form = {k: str(v) for k, v in STANDARD.items()}
    form.update(
        dev_engine="Rustduck", base_engine="Rustduck", dev_repo=REPO, base_repo=REPO,
        dev_branch=dev[0], base_branch=base[0], dev_bench=str(dev[1]), base_bench=str(base[1]),
        dev_network="", base_network="", dev_time_control=TC, base_time_control=TC,
        test_mode="SPRT", test_bounds=f"[{lo:.2f}, {hi:.2f}]",
        test_confidence=f"[{beta:.2f}, {alpha:.2f}]",   # OpenBench's order is [beta, alpha]
        test_max_games="0", workload_size="16", upload_pgns="FALSE", info=info,
        isa_regex="", uarch_regex="haswell" if haswell_only else "")
    return form


def get(path):
    with urllib.request.urlopen(URL + path, timeout=20) as resp:
        return resp.read().decode()


def test_info(test_id):
    return json.loads(get(f"/api/workload/{int(test_id)}/info/"))["info"]


def active_tests():
    """Unfinished tests and tunes shown on the index page."""
    ids = {int(x) for x in re.findall(r"/(?:test|tune|datagen)/(\d+)", get("/index/"))}
    rows = [test_info(i) for i in sorted(ids)]
    return [r for r in rows if r["approved"] and not r["finished"] and not r["deleted"]]


def lane_problems(active):
    out = []
    if len(active) >= MAX_ACTIVE:
        out.append(f"{len(active)} unfinished tests (limit {MAX_ACTIVE}): {[r['id'] for r in active]}")
    odd = [r["id"] for r in active if r["priority"] != STANDARD["priority"]]
    if odd:
        out.append(f"tests at another priority, which starve or are starved: {odd}")
    return out


def submit(form):
    user, password = os.environ["OB_USER"], os.environ["OB_PASSWORD"]
    jar = http.cookiejar.CookieJar()
    web = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))

    def post(path, data):
        token = next(c.value for c in jar if c.name == "csrftoken")
        body = urllib.parse.urlencode(dict(data, csrfmiddlewaretoken=token)).encode()
        return web.open(urllib.request.Request(URL + path, body, {"Referer": URL + path}), timeout=60)

    web.open(URL + "/login/", timeout=20).read()
    post("/login/", {"username": user, "password": password}).read()
    return post("/test/new/", form).geturl()


def elo_ci(penta):
    n = sum(penta)
    if n < 2:
        return None
    mu = sum(c * s for c, s in zip(penta, PAIR_SCORES)) / n
    se = math.sqrt(sum(c * (s - mu) ** 2 for c, s in zip(penta, PAIR_SCORES)) / n / n)

    def elo(x):
        x = min(max(x, 1e-6), 1 - 1e-6)
        return round(-400 * math.log10(1 / x - 1), 2)
    return [elo(mu), elo(mu - 1.96 * se), elo(mu + 1.96 * se)]


def verdict_row(t):
    """Audit row for a test's API record. `standard` is false if any setting drifted."""
    drift = [k for k, v in STANDARD.items() if t.get(k) != v]
    for s in ("dev", "base"):
        if t[f"{s}_time_control"] not in (TC, "10.0+0.10"):
            drift.append(f"{s}_time_control")
        if t[f"{s}_network"]:
            drift.append(f"{s}_network")
        if not re.fullmatch(r"[0-9a-f]{40}", t[s]["sha"]):
            drift.append(f"{s}_sha")
    bounds = (t["elolower"], t["eloupper"]), t["alpha"], t["beta"]
    kind = next((k for k, v in KINDS.items() if v == bounds), None) if t["test_mode"] == "SPRT" else None
    if kind is None:
        drift.append("bounds")
    if t["error"]:
        drift.append("crash or illegal move")
    if not t["finished"]:
        status = "running"
    elif t["test_mode"] != "SPRT":
        status = "no-sprt"      # OpenBench's green/red on a GAMES test is only wins >= losses
    elif t["passed"] or t["failed"]:
        status = "H1" if t["passed"] else "H0"
    else:
        status = "stopped"      # by hand, before a bound: never a pass
    return {"system": "openbench", "test": t["id"], "kind": kind, "status": status,
            "standard": not drift, "drift": drift,
            "dev_sha": t["dev"]["sha"], "dev_bench": t["dev"]["bench"],
            "base_sha": t["base"]["sha"], "base_bench": t["base"]["bench"],
            "nelo_bounds": [t["elolower"], t["eloupper"]], "alpha": t["alpha"], "beta": t["beta"],
            "llr": round(t["currentllr"], 3), "games": t["games"], "penta": t["penta"],
            "elo_logistic": elo_ci(t["penta"]), "created": t["creation"], "updated": t["updated"],
            "info": t["info"]}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    n = sub.add_parser("new")
    n.add_argument("branch")
    n.add_argument("--base", default="main", help="branch it forked from; the fork point is the base")
    n.add_argument("--exact-base", action="store_true", help="use --base itself (controls: two unrelated builds)")
    n.add_argument("--kind", choices=KINDS, default="screen")
    n.add_argument("--why", default="", help="one line: the question this test answers")
    n.add_argument("--haswell-only", action="store_true", help="time-management tests: skip the desktop")
    n.add_argument("--submit", action="store_true", help="really create the test")
    v = sub.add_parser("verdict")
    v.add_argument("test_id", type=int)
    args = ap.parse_args()

    if args.cmd == "verdict":
        print(json.dumps(verdict_row(test_info(args.test_id)), sort_keys=True))
        return
    git("fetch", "-q", "origin")
    tip, main_sha = pushed(args.branch), pushed(args.base)
    # By default the base is the fork point, so the test measures the branch's own change only.
    dev, base = side(tip), side(main_sha if args.exact_base else git("merge-base", tip, main_sha))
    problems = []
    moved = git("diff", "--name-only", base[0], main_sha, "--", *ENGINE_PATHS)
    if moved:
        problems.append(f"{args.base}'s engine changed since the fork point, rebase first: {moved.split()}")
    if dev[0] == base[0]:
        problems.append("both sides are the same commit")
    for ref, (sha, _) in ((args.branch, dev), ("the base", base)):
        if not git("ls-tree", sha, "Makefile"):
            problems.append(f"{ref} has no Makefile (workers cannot build it)")
    form = build_form(args.kind, dev, base, f"[{args.kind}] {args.branch}: {args.why}"[:1024],
                      args.haswell_only)
    print(json.dumps(form, indent=2, sort_keys=True))
    if args.submit:
        if not args.why:
            problems.append("--why is required")
        problems += lane_problems(active_tests())
    for p in problems:
        print(f"PROBLEM: {p}", file=sys.stderr)
    if not args.submit:
        print("dry run: nothing sent", file=sys.stderr)
    elif problems:
        sys.exit("not submitted")
    else:
        print(submit(form))


if __name__ == "__main__":
    main()
