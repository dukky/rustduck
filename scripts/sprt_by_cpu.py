#!/usr/bin/env python3
"""Split an SPRT's result by runner hardware class.

Every SPRT play shard uploads its fastchess log and a runner profile
(scripts/runner_profile.py: CPU model, L3, a short bench). This script
downloads the shard artifacts of every wave of one test and sums the
pentanomial counts per hardware class, so a change whose effect depends on
the machine (net size or shape, SIMD kernels, eval cost) can be checked on
the hardware testers use, not only on CI's mix:

    python3 scripts/sprt_by_cpu.py q-experts-s4-1219-1300
    python3 scripts/sprt_by_cpu.py --runs 50481840713,50485099857

Classes (what the engine runs on each):
    avx2       AVX2 only (Zen 3: EPYC 7763): the AVX2 kernels, testers' common case
    zen4       AVX-512 at half width (EPYC 9V74): AVX-512 L1/refresh, 256-bit FT update
    zen5       full-width AVX-512 (EPYC 9V45): every AVX-512 kernel, our best case
    intel512   AVX-512 Xeons: 256-bit FT update, AVX-512 elsewhere
    other      anything unrecognised (its model is listed)

Each game is still a fair paired comparison on one machine; the split only
shows whether the average hides a hardware-dependent effect. Small classes
have wide intervals: read them as a check, not a second verdict.
"""
import argparse
import glob
import json
import os
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sprt  # noqa: E402


def cpu_class(model):
    m = model.upper()
    if "EPYC 7763" in m or re.search(r"EPYC 7\d\d3", m):
        return "avx2"
    if "9V74" in m or re.search(r"EPYC 9\d\d4", m):
        return "zen4"
    if "9V45" in m or re.search(r"EPYC 9\d\d5", m):
        return "zen5"
    if "XEON" in m:
        return "intel512"
    return "other"


def runs_for_test(test_id, limit):
    out = subprocess.run(
        ["gh", "run", "list", "--workflow", "sprt.yml", "-L", str(limit),
         "--json", "databaseId,displayTitle,status"],
        check=True, capture_output=True, text=True).stdout
    runs = []
    for r in json.loads(out):
        title = r["displayTitle"]
        if title.startswith(f"SPRT {test_id} wave ") and r["status"] == "completed":
            runs.append(r["databaseId"])
    return runs


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("test_id", nargs="?", help="SPRT test id (the run name without 'SPRT' and 'wave N')")
    ap.add_argument("--runs", help="comma-separated run ids instead of a test id")
    ap.add_argument("--limit", type=int, default=200, help="recent SPRT runs to search (default 200)")
    ap.add_argument("--json", help="also write the split to this file")
    a = ap.parse_args()
    if a.runs:
        runs = [int(x) for x in a.runs.split(",") if x]
    elif a.test_id:
        runs = runs_for_test(a.test_id, a.limit)
    else:
        ap.error("give a test id or --runs")
    if not runs:
        sys.exit(f"no completed waves found for {a.test_id!r} in the last {a.limit} SPRT runs")

    per = {}
    models = {}
    with tempfile.TemporaryDirectory() as tmp:
        for run in runs:
            d = os.path.join(tmp, str(run))
            r = subprocess.run(["gh", "run", "download", str(run), "-p", "shard-*", "-D", d],
                               capture_output=True, text=True)
            if r.returncode != 0:
                print(f"run {run}: download failed ({r.stderr.strip()[:120]}); skipped", file=sys.stderr)
                continue
            for log in glob.glob(os.path.join(d, "**", "fastchess-*.log"), recursive=True):
                shard = re.search(r"fastchess-(\d+)\.log$", log).group(1)
                prof = glob.glob(os.path.join(os.path.dirname(log), f"runner-{shard}.json"))
                model = "unknown"
                if prof:
                    try:
                        model = json.load(open(prof[0])).get("model", "unknown")
                    except (OSError, ValueError):
                        pass
                try:
                    p = sprt.ptnml_from_fastchess_log(log)
                except ValueError:
                    continue
                c = cpu_class(model)
                per[c] = [x + y for x, y in zip(per.get(c, [0] * 5), p)]
                models.setdefault(c, {}).setdefault(model, 0)
                models[c][model] += 1

    if not per:
        sys.exit("no shard logs found (artifacts expired?)")
    total = [sum(v[i] for v in per.values()) for i in range(5)]
    rows = []
    print(f"{len(runs)} wave(s)\n")
    print(f"{'class':9s} {'games':>6s} {'Elo':>7s}  95% CI            shards  models")
    for c in ["avx2", "zen4", "zen5", "intel512", "other", "all"]:
        p = total if c == "all" else per.get(c)
        if not p or sum(p) == 0:
            continue
        elo, lo, hi = sprt.elo_estimate(p)
        shards = sum(models.get(c, {}).values()) if c != "all" else sum(sum(m.values()) for m in models.values())
        names = "" if c == "all" else ", ".join(f"{k} x{v}" for k, v in models[c].items())
        print(f"{c:9s} {2 * sum(p):6d} {elo:+7.1f}  [{lo:+6.1f}, {hi:+6.1f}]  {shards:6d}  {names}")
        rows.append(dict(cls=c, games=2 * sum(p), ptnml=p, elo=elo, ci95=[lo, hi], shards=shards))
    if a.json:
        json.dump(dict(runs=runs, classes=rows), open(a.json, "w"), indent=2)


if __name__ == "__main__":
    main()
