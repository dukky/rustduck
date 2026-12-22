#!/usr/bin/env python3
"""Several search changes in one match: plan it, submit it to OpenBench, read it back.

  combined.py plan <config.json> --block single|1|2     print a block's tests (dry run)
        --submit                    create them (needs OB_USER, OB_PASSWORD) and record each test's
                                    id, block and row in <config>.manifest.json; run it again to
                                    finish a block whose submission was interrupted
  combined.py analyse <config.json>    read the tests in the manifest, print each change's Elo
        --records FILE              use saved API records (a JSON list) instead of the server
  combined.py simulate <config.json> [--reps N]         error rates of the config's rule

Every change sits behind a UCI switch in one binary. A test is a row of signs: side A has the
"+" changes on and the "-" ones off, side B exactly the opposite. OpenBench plays each opening
twice with colours swapped, so a row is an ordinary OpenBench test with two option strings.
Block "single" tests each change alone against main's settings; a calibration compares it with
blocks 1 and 2.

What a number means. A change's effect is Elo(on) - Elo(off), averaged over the other changes
being on and off. A two-way interaction I between two changes adds I/2 to both effects and
nothing else: blocks 1 and 2 CANNOT show it, not even as misfit, though the four effects still
add up to the value of all four changes together. Three-way interactions do show as misfit.
All eight tests of blocks 1 and 2 are always played: leaving a change out half way would change
what the other effects mean.

Results nominate; they never merge a change. Design and rules: docs/combined-match.md.
"""
import argparse
import collections
import hashlib
import json
import math
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ob_lane  # noqa: E402

SCORES = (0.0, 0.25, 0.5, 0.75, 1.0)
Z95 = 1.959964
COMMON = "Threads=1 Hash=256"
MAX_OVERSHOOT = 200     # games a test may end above its target
# OpenBench test 40 (search-hist-stack, 10+0.1, Hash 256): pair results for the simulations.
PAIR_SHAPE = (28, 955, 1973, 1021, 24)


# ---- design ------------------------------------------------------------------

def design(block, config):
    """[(a, b)], one per test: the on/off levels (1/0) of four changes on each side."""
    if block == "single":
        mains = tuple(c["main"] for c in config["changes"])
        return [tuple(tuple(level if k == i else m for k, m in enumerate(mains)) for level in (1, 0)) for i in range(4)]
    signs = {"1": ("++++", "++--", "+-+-", "+--+"),     # orthogonal; product of signs +
             "2": ("+++-", "++-+", "+-++", "-+++")}     # orthogonal; product of signs -
    rows = []
    for s in signs[block]:
        a = tuple(int(c == "+") for c in s)
        rows.append((a, tuple(1 - x for x in a)))
    return rows


def option_string(changes, levels):
    return " ".join([COMMON] + [c["on" if v else "off"] for c, v in zip(changes, levels)])


# ---- analysis ----------------------------------------------------------------

def elo(score):
    return -400 * math.log10(1 / score - 1)


def moments(penta):
    n = sum(penta)
    mean = sum(c * s for c, s in zip(penta, SCORES)) / n
    return n, mean, sum(c * (s - mean) ** 2 for c, s in zip(penta, SCORES)) / n


def invert(m):
    n = len(m)
    a = [list(row) + [float(i == j) for j in range(n)] for i, row in enumerate(m)]
    for c in range(n):
        p = max(range(c, n), key=lambda r: abs(a[r][c]))
        if abs(a[p][c]) < 1e-9:
            raise ValueError("these tests cannot separate the changes; play the whole block")
        a[c], a[p] = a[p], a[c]
        a[c] = [v / a[c][c] for v in a[c]]
        for r in range(n):
            if r != c:
                f = a[r][c]
                a[r] = [v - f * w for v, w in zip(a[r], a[c])]
    return [row[n:] for row in a]


def chi2_tail(x, df):
    """P(chi-square with df degrees of freedom > x)."""
    if df <= 0:
        return 1.0
    x = max(x, 0.0)
    if df % 2:
        total, term = math.erfc(math.sqrt(x / 2)), math.sqrt(2 * x / math.pi) * math.exp(-x / 2)
        for k in range(1, df, 2):
            total += term
            term *= x / (k + 2)
        return total
    total, term = 0.0, math.exp(-x / 2)
    for k in range(df // 2):
        total += term
        term *= x / 2 / (k + 1)
    return total


def fit(rows):
    """Least squares in Elo. rows: [(a, b, penta)]. One pooled pair variance is used, because a
    row's own variance is correlated with its score."""
    stats = [moments(p) for _, _, p in rows]
    total = sum(n for n, _, _ in stats)
    var = sum(n * v for n, _, v in stats) / total
    xs, ys, ws = [], [], []
    for (a, b, _), (n, mean, _) in zip(rows, stats):
        slope = 400 / math.log(10) / (mean * (1 - mean))
        xs.append([p - q for p, q in zip(a, b)])
        ys.append(elo(mean))
        ws.append(n / (var * slope * slope))
    k = len(xs[0])
    cov = invert([[sum(w * x[i] * x[j] for w, x in zip(ws, xs)) for j in range(k)] for i in range(k)])
    rhs = [sum(w * x[i] * y for w, x, y in zip(ws, xs, ys)) for i in range(k)]
    beta = [sum(c * r for c, r in zip(row, rhs)) for row in cov]
    misfit = sum(w * (y - sum(p * q for p, q in zip(x, beta))) ** 2 for w, x, y in zip(ws, xs, ys))
    df = len(rows) - k
    return {"effect": beta, "se": [math.sqrt(cov[i][i]) for i in range(k)], "cov": cov,
            "misfit": misfit, "df": df, "p_fit": chi2_tail(misfit, df), "games": 2 * total}


def joint(gaps, cov):
    """d' C^-1 d"""
    inverse = invert(cov)
    return sum(x * inverse[i][j] * y for i, x in enumerate(gaps) for j, y in enumerate(gaps))


def singles(rows):
    """[(elo, standard error)] of the block "single", in the order of the changes."""
    out = []
    for r in rows:
        n, mean, var = moments(r[2])
        out.append((elo(mean), math.sqrt(var / n) * 400 / math.log(10) / (mean * (1 - mean))))
    return out


def calibration_verdict(config, blocks):
    """(passed, reasons, z of each change, joint p, combined fit). The rule is fixed in the
    config before any game is played."""
    rule, why, result = config["rule"], [], fit(blocks["1"] + blocks["2"])
    alone = singles(blocks["single"])
    gaps = [e - x for e, (x, _) in zip(result["effect"], alone)]
    # The combined effects are correlated (rows have unequal weights), so use the whole matrix.
    cov = [[v + (alone[i][1] ** 2 if i == j else 0) for j, v in enumerate(row)] for i, row in enumerate(result["cov"])]
    zs = [g / math.sqrt(cov[i][i]) for i, g in enumerate(gaps)]
    p = chi2_tail(joint(gaps, cov), len(gaps))
    for c, e, s in zip(config["changes"], result["effect"], result["se"]):
        if c["sign"] * e <= Z95 * s:
            why.append(f"{c['name']} did not show its known {'gain' if c['sign'] > 0 else 'loss'}")
    if p < rule["min_p_agreement"]:
        why.append(f"the combined match disagrees with the single tests (joint p {p:.3f})")
    if result["p_fit"] < rule["min_p_fit"]:
        why.append(f"the eight tests do not add up (misfit p {result['p_fit']:.4f})")
    return not why, why, zs, p, result


def batch_verdict(rule, effect):
    return "nominate" if effect >= rule["nominate_at"] else "do not nominate"


# ---- OpenBench ---------------------------------------------------------------

def form(config, block, number, a, b, sha, bench):
    side = (sha, bench)
    f = ob_lane.build_form("screen", side, side, "", haswell_only=True)
    label = "".join("+" if p > q else "-" if p < q else str(p) for p, q in zip(a, b))
    names = ", ".join(c["name"] for c in config["changes"])
    f.update(test_mode="GAMES", test_max_games=str(config["games_per_test"][block]),
             dev_options=option_string(config["changes"], a), base_options=option_string(config["changes"], b),
             info=f"[combined {config['name']} block {block} test {number}] signs {label} for: {names}. "
                  "One part of a joint match: its own Elo and colour mean nothing.")
    return f


def plan_forms(config, block):
    return [form(config, block, n, a, b, config["sha"], config["bench"])
            for n, (a, b) in enumerate(design(block, config), 1)]


def design_digest(config):
    """Changes to the design, the commit or the rule after the first submission are refused."""
    return hashlib.sha256(json.dumps(config, sort_keys=True).encode()).hexdigest()


def record_problems(config, entry, t):
    """What is wrong with API record `t` for the planned test `entry` ({id, block, row})."""
    want, bad = plan_forms(config, entry["block"])[entry["row"] - 1], []

    def check(ok, what):
        if not ok:
            bad.append(what)
    check(t["id"] == entry["id"], "id")
    check(t["info"] == want["info"], "description (another block or row)")
    for key in ("dev_options", "base_options", "dev_network", "base_network", "test_mode", "uarch_regex", "isa_regex"):
        check(t[key] == want[key], key)
    for key, value in ob_lane.STANDARD.items():
        if key not in ("dev_options", "base_options"):
            check(t[key] == value, key)
    for side in ("dev", "base"):
        check(t[side]["sha"] == config["sha"], f"{side} commit")
        check(t[side]["bench"] == config["bench"], f"{side} bench")
        check(t[f"{side}_time_control"] in (ob_lane.TC, "10.0+0.10"), f"{side} time control")
    check(t["approved"] is True, "not approved")
    check(t["deleted"] is False, "deleted")
    check(t["error"] is False, "crash or illegal move")
    check(t["finished"] is True, "unfinished")
    target, penta, games = config["games_per_test"][entry["block"]], t["penta"], t["games"]
    check(t["max_games"] == target, "planned games")
    counts = isinstance(penta, list) and len(penta) == 5 and all(type(n) is int and n >= 0 for n in penta)
    check(counts, "pair counts")
    if counts:
        check(2 * sum(penta) == games, f"pair counts hold {2 * sum(penta)} games, not {games}")
        check(sum(1 for n in penta if n) > 1, "all pairs have the same result")
    # Machines finish the batch they are on, so a test ends a little over its target. All pairs
    # played count, because the overshoot does not depend on the results.
    check(target <= games <= target + MAX_OVERSHOOT, f"{games} games for a target of {target}")
    return bad


def blocks_from_records(config, manifest, records):
    """{block: rows in plan order} of every block that was submitted. Raises unless each such
    block has all its tests, each test appears once, and every record is as planned."""
    if manifest["design"] != design_digest(config):
        raise ValueError("the config changed after the tests were submitted")
    slots = [(e["block"], e["row"]) for e in manifest["tests"]]
    ids = [e["id"] for e in manifest["tests"]]
    blocks = [b for b in ("single", "1", "2") if any(s[0] == b for s in slots)]
    need = [(b, n + 1) for b in blocks for n in range(len(design(b, config)))]
    if not slots or sorted(slots) != sorted(need) or len(set(ids)) != len(ids):
        raise ValueError(f"the manifest does not hold whole blocks, each test once: {sorted(slots)}")
    by_id = {t["id"]: t for t in records}
    if len(by_id) != len(records) or set(by_id) != set(ids):
        raise ValueError(f"records {sorted(t['id'] for t in records)} are not the submitted tests {sorted(ids)}")
    wrong = [f"test {e['id']} (block {e['block']} row {e['row']}): {', '.join(bad)}"
             for e in manifest["tests"] if (bad := record_problems(config, e, by_id[e["id"]]))]
    if wrong:
        raise ValueError("\n  ".join(["these tests are not as planned"] + wrong))
    at = {(e["block"], e["row"]): by_id[e["id"]]["penta"] for e in manifest["tests"]}
    return {b: [(x, y, at[b, n]) for n, (x, y) in enumerate(design(b, config), 1)] for b in blocks}


def submit_block(config, block, manifest, save, server=ob_lane):
    """Create the block's missing tests, saving the manifest after each one. A test that exists
    but was not recorded (an interrupted run) is adopted by its description, not created twice."""
    done = {e["row"] for e in manifest["tests"] if e["block"] == block}
    todo = [(n, f) for n, f in enumerate(plan_forms(config, block), 1) if n not in done]
    active = server.active_tests()
    named = {f["info"]: n for n, f in todo}
    known = {e["id"] for e in manifest["tests"]}
    for t in active:
        if t["info"] in named and t["id"] not in known:
            manifest["tests"].append({"block": block, "row": named.pop(t["info"]), "id": t["id"]})
            save(manifest)
    todo = [(n, f) for n, f in todo if f["info"] in named]
    problems = [] if len(active) + len(todo) <= server.MAX_ACTIVE else [
        f"{len(active)} tests are open and this adds {len(todo)} (limit {server.MAX_ACTIVE})"]
    odd = [t["id"] for t in active if t["priority"] != ob_lane.STANDARD["priority"]]
    if odd:
        problems.append(f"open tests at another priority: {odd}")
    if problems:
        raise ValueError("; ".join(problems))
    for n, f in todo:
        server.submit(f)
        new = [t["id"] for t in server.active_tests() if t["info"] == f["info"]]
        if len(new) != 1:
            raise ValueError(f"block {block} row {n}: {len(new)} open tests have its description after submitting; "
                             "look at the server before running this again")
        manifest["tests"].append({"block": block, "row": n, "id": new[0]})
        save(manifest)


# ---- simulation --------------------------------------------------------------

def tilted(target, shape=PAIR_SHAPE):
    """The pair distribution `shape`, exponentially tilted to an Elo of `target`."""
    want, lo, hi = 1 / (1 + 10 ** (-target / 400)), -30.0, 30.0
    for _ in range(60):
        mid = (lo + hi) / 2
        w = [c * math.exp(mid * s) for c, s in zip(shape, SCORES)]
        if sum(x * s for x, s in zip(w, SCORES)) / sum(w) < want:
            lo = mid
        else:
            hi = mid
    return [x / sum(w) for x in w]


def play(rng, elo_diff, pairs):
    got = collections.Counter(rng.choices(range(5), weights=tilted(elo_diff), k=pairs))
    return [got[i] for i in range(5)]


def true_diff(a, b, effects, main, inter=None, triple=None):
    """Elo of side A over side B. `effects`: on minus off for each change with the others at
    main's setting; interactions act between changes that are away from main's setting."""
    def value(x):
        away = [p != q for p, q in zip(x, main)]
        v = sum(e for e, on in zip(effects, x) if on)
        v += sum(i for (p, q), i in (inter or {}).items() if away[p] and away[q])
        return v + sum(i for (p, q, r), i in (triple or {}).items() if away[p] and away[q] and away[r])
    return value(a) - value(b)


def simulate(rng, config, effects, inter=None, triple=None, blocks=("1", "2")):
    main = [c["main"] for c in config["changes"]]
    return [(a, b, play(rng, true_diff(a, b, effects, main, inter, triple), config["games_per_test"][block] // 2))
            for block in blocks for a, b in design(block, config)]


def simulate_calibration(rng, config, effects, match=None, inter=None):
    """`match`: the effects as blocks 1 and 2 see them, if a fault changes them there."""
    return {"single": simulate(rng, config, effects, inter, blocks=("single",)),
            "1": simulate(rng, config, match or effects, inter, blocks=("1",)),
            "2": simulate(rng, config, match or effects, inter, blocks=("2",))}


def faults(changes):
    """[(name, effects seen by the single tests, effects seen by the combined match)]"""
    names = [c["name"] for c in changes]
    same = lambda e: list(e)  # noqa: E731

    def scaled(who, f):
        return lambda e: [x * f if i in who else x for i, x in enumerate(e)]

    def swapped(i, j):
        return lambda e: [e[j] if k == i else e[i] if k == j else x for k, x in enumerate(e)]
    out = [(f"{n}: switch dead everywhere", scaled({i}, 0), scaled({i}, 0)) for i, n in enumerate(names)]
    out += [(f"{n}: dead in the combined match only", same, scaled({i}, 0)) for i, n in enumerate(names)]
    out += [(f"{n}: reversed in the combined match", same, scaled({i}, -1)) for i, n in enumerate(names)]
    out += [(f"{names[i]} and {names[j]} swapped", same, swapped(i, j)) for i in range(4) for j in range(i + 1, 4)]
    return out + [("all switches dead", scaled(range(4), 0), scaled(range(4), 0)),
                  ("combined match shows half the effects", same, scaled(range(4), 0.5)),
                  ("combined match shows 3/4 of the effects", same, scaled(range(4), 0.75))]


def cmd_simulate(config, a):
    rng, changes = random.Random(a.seed), config["changes"]
    if config["kind"] == "batch":
        print("chance of nomination for each change (all four have the same true value)")
        for value in (-3, 0, 1, 2, 3, 5):
            hits = sum(e >= config["rule"]["nominate_at"] for _ in range(a.reps)
                       for e in fit(simulate(rng, config, [value] * 4))["effect"])
            print(f"  true {value:+d}: {100 * hits / a.reps / 4:3.0f}%")
        return

    def passes(single=list, match=list, inter_sd=0.0):
        ok = 0
        for _ in range(a.reps):
            e = [rng.gauss(*c["guess"]) for c in changes]
            inter = {(i, j): rng.gauss(0, inter_sd) for i in range(4) for j in range(i)}
            ok += calibration_verdict(config, simulate_calibration(rng, config, single(e), match(e), inter))[0]
        return 100 * ok / a.reps
    print("chance that the calibration passes")
    for sd in (0, 1, 3, 6, 10):
        print(f"  {f'sound, interactions of sd {sd} Elo':55s} {passes(inter_sd=sd):5.1f}%")
    print("chance that a faulty set-up passes anyway")
    for name, single, match in faults(changes):
        print(f"  {name:55s} {passes(single, match):5.1f}%")


# ---- commands ----------------------------------------------------------------

def manifest_path(a):
    return re.sub(r"\.json$", "", a.config) + ".manifest.json"


def load_manifest(a, config):
    if not os.path.exists(manifest_path(a)):
        return {"design": design_digest(config), "tests": []}
    with open(manifest_path(a)) as fh:
        return json.load(fh)


def cmd_plan(config, a):
    if a.block not in config["games_per_test"]:
        raise SystemExit("this config does not plan that")
    forms = plan_forms(config, a.block)
    for f in forms:
        print(f["info"], f"\n  A: {f['dev_options']}\n  B: {f['base_options']}")
    print(f"commit {config['sha']}, bench {config['bench']}, {len(forms)} tests x {forms[0]['test_max_games']} games, "
          f"{forms[0]['dev_time_control']}, {forms[0]['book_name']}, machines {forms[0]['uarch_regex']}")
    if not a.submit:
        print("dry run: nothing sent", file=sys.stderr)
        return
    if config.get("blocked"):
        raise SystemExit(f"not submitted: {config['blocked']}")
    if not re.fullmatch(r"[0-9a-f]{40}", config["sha"]) or not ob_lane.git("branch", "-r", "--contains", config["sha"]):
        raise SystemExit("not submitted: the commit is not on origin")
    manifest = load_manifest(a, config)
    if manifest["design"] != design_digest(config):
        raise SystemExit("not submitted: the config changed after the first tests were submitted")

    def save(m):
        with open(manifest_path(a) + ".tmp", "w") as fh:
            json.dump(m, fh, indent=1)
        os.replace(manifest_path(a) + ".tmp", manifest_path(a))
    try:
        submit_block(config, a.block, manifest, save)
    except ValueError as e:
        raise SystemExit(f"block not complete: {e}")
    print(f"block {a.block} submitted: tests {[e['id'] for e in manifest['tests'] if e['block'] == a.block]}")
    print(f"commit {manifest_path(a)}")


def cmd_analyse(config, a):
    manifest = load_manifest(a, config)
    if a.records:
        with open(a.records) as fh:
            records = json.load(fh)
    else:
        records = [ob_lane.test_info(e["id"]) for e in manifest["tests"]]
    try:
        report(config, blocks_from_records(config, manifest, records))
    except ValueError as e:
        raise SystemExit(f"not analysed: {e}")


def report(config, blocks):
    print(f"{sum(2 * sum(r[2]) for b in blocks.values() for r in b)} games; whole blocks: {', '.join(blocks)}")
    if "single" in blocks:
        print("each change alone")
        for c, (e, s) in zip(config["changes"], singles(blocks["single"])):
            print(f"  {c['name']:24s} {e:+6.1f} [{e - Z95 * s:+.1f}, {e + Z95 * s:+.1f}]")
    match = blocks.get("1", []) + blocks.get("2", [])
    if not match:
        return
    r = fit(match)
    whole = set(blocks) == set(config["games_per_test"])
    print("combined match")
    for c, e, s in zip(config["changes"], r["effect"], r["se"]):
        line = f"  {c['name']:24s} {e:+6.1f} [{e - Z95 * s:+.1f}, {e + Z95 * s:+.1f}]"
        print(line + (f"   {batch_verdict(config['rule'], e)}" if config["kind"] == "batch" and whole else ""))
    se = math.sqrt(sum(sum(row) for row in r["cov"]))
    total = sum(r["effect"])
    print(f"  {'all four together':24s} {total:+6.1f} [{total - Z95 * se:+.1f}, {total + Z95 * se:+.1f}]")
    if r["df"] > 0:
        print(f"  misfit chi-square {r['misfit']:.1f} on {r['df']} degrees of freedom, p {r['p_fit']:.3f}"
              " (cannot show two-way interactions)")
    if not whole:
        print("no verdict before all blocks are in")
    elif config["kind"] == "calibration":
        ok, why, zs, p, _ = calibration_verdict(config, blocks)
        print("combined minus single, in standard errors: " + ", ".join(f"{z:+.1f}" for z in zs) + f"; joint p {p:.3f}")
        print("CALIBRATION PASSED" if ok else "CALIBRATION FAILED: " + "; ".join(why))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("plan")
    p.add_argument("--block", choices=("single", "1", "2"), required=True)
    p.add_argument("--submit", action="store_true", help="really create the tests")
    q = sub.add_parser("analyse")
    q.add_argument("--records")
    s = sub.add_parser("simulate")
    s.add_argument("--reps", type=int, default=2000)
    s.add_argument("--seed", type=int, default=1)
    for x in (p, q, s):
        x.add_argument("config")
    a = ap.parse_args()
    config = json.load(open(a.config))
    {"plan": cmd_plan, "analyse": cmd_analyse, "simulate": cmd_simulate}[a.cmd](config, a)


if __name__ == "__main__":
    main()
