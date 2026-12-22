#!/usr/bin/env python3
"""Several search changes in one match: plan it, submit it to OpenBench, read it back.

  combined.py plan <config.json> [--block 1|2|hold] [--drop NAME]   print the tests of a block (dry run)
        --submit                                        create them (needs OB_USER, OB_PASSWORD)
  combined.py analyse <config.json> <test id> ...       read finished tests, print each change's Elo
        --rows FILE     read saved API records (a JSON list) instead of the server
  combined.py simulate <config.json> [--reps N]         error rates of the config's pass rule

Every change sits behind a UCI switch in one binary. A test is a row of signs: side A has the
"+" changes on and the "-" ones off, side B exactly the opposite. OpenBench plays each opening
twice with colours swapped, so a row is an ordinary OpenBench test with two option strings.

What a number means. A change's effect is Elo(on) - Elo(off), averaged over the other changes
being on and off. A two-way interaction I between two changes adds I/2 to both effects and
nothing else, so the effects of all changes still add up to the value of switching all of them
on. Three-way interactions show up as misfit between blocks 1 and 2. Block "hold" (config
"suspect": [i, j]) also plays each of two changes with the other held fixed, which measures I.

Results nominate; they never merge a change. Design and rules: docs/combined-match.md.
"""
import argparse
import collections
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
# OpenBench test 40 (search-hist-stack, 10+0.1, Hash 256): pair results for the simulations.
PAIR_SHAPE = (28, 955, 1973, 1021, 24)


# ---- design ------------------------------------------------------------------

def design(block, suspect=None):
    """[(a, b)], one per test: the on/off levels (1/0) of four changes on each side."""
    signs = {"1": ("++++", "++--", "+-+-", "+--+"),     # orthogonal; product of signs +
             "2": ("+++-", "++-+", "+-++", "-+++")}     # orthogonal; product of signs -
    if block in signs:
        rows = []
        for s in signs[block]:
            a = tuple(int(c == "+") for c in s)
            rows.append((a, tuple(1 - x for x in a)))
        return rows
    if block != "hold" or not suspect:
        raise SystemExit(f"unknown block {block!r}, or no \"suspect\" pair in the config")
    i, j = suspect
    k, l = (x for x in range(4) if x not in suspect)
    rows = []
    for flip in (0, 1):
        for vary, hold, level, sign in ((i, j, 1, 1), (i, j, 0, 0), (j, i, 1, 0), (j, i, 0, 1)):
            a, b = [0] * 4, [0] * 4
            a[vary] = 1
            a[hold] = b[hold] = level
            a[k], b[k] = sign, 1 - sign
            a[l], b[l] = sign ^ flip, 1 - (sign ^ flip)
            rows.append((tuple(a), tuple(b)))
    return rows


def regressors(a, b, pairs=()):
    """Main effects (averaged over the others), then the listed two-way interactions."""
    x = [p - q for p, q in zip(a, b)]
    return x + [(a[i] - .5) * (a[j] - .5) - (b[i] - .5) * (b[j] - .5) for i, j in pairs]


def option_string(changes, levels):
    return " ".join([COMMON] + [c["on" if v else "off"] for c, v in zip(changes, levels)])


def options(text):
    return dict(part.split("=", 1) for part in text.split())


def levels_of(changes, text):
    """Levels a test's option string sets; raises if a switch is missing, odd or unknown."""
    got, out, known = options(text), [], set(options(COMMON))
    for key, value in options(COMMON).items():
        if got.get(key) != value:
            raise ValueError(f"{key} is {got.get(key)}, not {value}")
    for c in changes:
        on, off = options(c["on"]), options(c["off"])
        known |= set(on)
        seen = {k: got.get(k) for k in on}
        if seen not in (on, off):
            raise ValueError(f"{c['name']}: {seen}")
        out.append(int(seen == on))
    if set(got) - known:
        raise ValueError(f"unknown options {sorted(set(got) - known)}")
    return tuple(out)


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


def fit(rows, pairs=()):
    """Least squares in Elo. rows: [(a, b, penta)]. One pooled pair variance is used, because a
    row's own variance is correlated with its score."""
    stats = [moments(p) for _, _, p in rows]
    total = sum(n for n, _, _ in stats)
    var = sum(n * v for n, _, v in stats) / total
    xs, ys, ws = [], [], []
    for (a, b, _), (n, mean, _) in zip(rows, stats):
        slope = 400 / math.log(10) / (mean * (1 - mean))
        xs.append(regressors(a, b, pairs))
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


def agreement(changes, result):
    """z of each effect against its earlier result, and the joint p-value."""
    zs = []
    for c, e, s in zip(changes, result["effect"], result["se"]):
        ref, half = c["earlier"]
        zs.append((e - ref) / math.hypot(s, half / Z95))
    return zs, chi2_tail(sum(z * z for z in zs), len(zs))


def calibration_verdict(config, result):
    """(passed, reasons). The rule is fixed in the config before any game is played."""
    rule, why = config["rule"], []
    zs, p = agreement(config["changes"], result)
    if p < rule["min_p_agreement"]:
        why.append(f"estimates disagree with the earlier results (joint p {p:.3f})")
    for c, z, e, s in zip(config["changes"], zs, result["effect"], result["se"]):
        if abs(z) > rule["max_z"]:
            why.append(f"{c['name']} is {z:+.1f} standard errors from its earlier result")
        if c.get("must_lose") and e + Z95 * s >= 0:
            why.append(f"{c['name']} is a known loss but was not found to be one")
    if result["p_fit"] < rule["min_p_fit"]:
        why.append(f"the tests do not add up (misfit p {result['p_fit']:.4f})")
    return not why, why


def batch_verdict(rule, effect):
    return "nominate" if effect >= rule["nominate_at"] else "do not nominate"


# ---- OpenBench ---------------------------------------------------------------

def form(config, block, number, a, b, sha, bench):
    side = (sha, bench)
    f = ob_lane.build_form("screen", side, side, "", haswell_only=True)
    label = "".join("+" if p > q else "-" if p < q else str(p) for p, q in zip(a, b))
    names = ", ".join(c["name"] for c in config["changes"])
    f.update(test_mode="GAMES", test_max_games=str(config["games_per_test"]),
             dev_options=option_string(config["changes"], a), base_options=option_string(config["changes"], b),
             info=f"[combined {config['name']} block {block} test {number}] signs {label} for: {names}. "
                  "One part of a joint match: its own Elo and colour mean nothing.")
    return f


def row_from_record(config, t):
    """(a, b, penta) from an API record, checked against the config."""
    bad = [k for k in ob_lane.STANDARD if k not in ("dev_options", "base_options") and t.get(k) != ob_lane.STANDARD[k]]
    if t["dev"]["sha"] != t["base"]["sha"] or t["dev"]["sha"] != config["sha"]:
        bad.append("commit")
    if t["test_mode"] != "GAMES" or t["max_games"] != config["games_per_test"]:
        bad.append("games")
    if any(t[f"{s}_time_control"] not in (ob_lane.TC, "10.0+0.10") or t[f"{s}_network"] for s in ("dev", "base")):
        bad.append("time control or net")
    if t["uarch_regex"] != "haswell":
        bad.append("machines")
    if t["error"]:
        bad.append("crash or illegal move")
    if not t["finished"] or t["games"] < config["games_per_test"]:
        bad.append(f"unfinished ({t['games']} games)")
    if bad:
        raise ValueError(f"test {t['id']}: {', '.join(bad)}")
    return (levels_of(config["changes"], t["dev_options"]), levels_of(config["changes"], t["base_options"]), t["penta"])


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


def true_diff(a, b, alone, inter=None, triple=None):
    """Elo of side A over side B. `alone`: each change's value on top of main with the others off."""
    def value(x):
        v = sum(e for e, on in zip(alone, x) if on)
        v += sum(i for (p, q), i in (inter or {}).items() if x[p] and x[q])
        return v + sum(i for (p, q, r), i in (triple or {}).items() if x[p] and x[q] and x[r])
    return value(a) - value(b)


def simulate(rng, config, alone, inter=None, triple=None, blocks=("1", "2")):
    rows = []
    for block in blocks:
        for a, b in design(block, config.get("suspect")):
            rows.append((a, b, play(rng, true_diff(a, b, alone, inter, triple), config["games_per_test"] // 2)))
    return rows


def cmd_simulate(config, a):
    rng, changes = random.Random(a.seed), config["changes"]
    if config["kind"] == "batch":
        print("chance of nomination for each change (all four have the same true value)")
        for value in (-3, 0, 1, 2, 3, 5):
            hits = sum(e >= config["rule"]["nominate_at"] for _ in range(a.reps)
                       for e in fit(simulate(rng, config, [value] * 4))["effect"])
            print(f"  true {value:+d}: {100 * hits / a.reps / 4:3.0f}%")
        return
    known = [c["earlier"][0] for c in changes]
    half = [c["earlier"][1] / Z95 for c in changes]
    six = [(i, j) for i in range(4) for j in range(i)]

    def drawn(inter_sd=0.0, shift=None):
        """True values consistent with the earlier results, seen through a new match."""
        alone = [rng.gauss(m, s) for m, s in zip(known, half)]
        if shift:
            alone = shift(alone)
        return simulate(rng, config, alone, {p: rng.gauss(0, inter_sd) for p in six})
    cases = (
        ("method works, no interactions", drawn),
        ("works, interactions sd 1", lambda: drawn(1)),
        ("works, interactions sd 3", lambda: drawn(3)),
        ("works, interactions sd 6", lambda: drawn(6)),
        ("switches never reach the engine", lambda: drawn(shift=lambda e: [0] * 4)),
        ("effects shrunk to half", lambda: drawn(shift=lambda e: [x / 2 for x in e])),
        ("signs reversed", lambda: drawn(shift=lambda e: [-x for x in e])),
        ("two switches mixed up (1 and 4)", lambda: drawn(shift=lambda e: [e[3], e[1], e[2], e[0]])),
        ("two switches mixed up (3 and 4)", lambda: drawn(shift=lambda e: [e[0], e[1], e[3], e[2]])),
    )
    print("chance that the calibration passes")
    for name, make in cases:
        ok = sum(calibration_verdict(config, fit(make()))[0] for _ in range(a.reps))
        print(f"  {name:36s} {100 * ok / a.reps:3.0f}%")


# ---- commands ----------------------------------------------------------------

def without(rows, dropped):
    """The same tests with the dropped changes off on both sides. The others stay balanced."""
    return [tuple(tuple(0 if i in dropped else v for i, v in enumerate(side)) for side in row) for row in rows]


def cmd_plan(config, a):
    sha, bench = config["sha"], config["bench"]
    names = [c["name"] for c in config["changes"]]
    rows = without(design(a.block, config.get("suspect")), {names.index(d) for d in a.drop})
    forms = [form(config, a.block, n, x, y, sha, bench) for n, (x, y) in enumerate(rows, 1)]
    for f in forms:
        print(f["info"], f"\n  A: {f['dev_options']}\n  B: {f['base_options']}")
    print(f"commit {sha}, bench {bench}, {len(forms)} tests x {config['games_per_test']} games, "
          f"{forms[0]['dev_time_control']}, {forms[0]['book_name']}, machines {forms[0]['uarch_regex']}")
    if not a.submit:
        print("dry run: nothing sent", file=sys.stderr)
        return
    if not re.fullmatch(r"[0-9a-f]{40}", sha) or ob_lane.git("branch", "-r", "--contains", sha) == "":
        raise SystemExit("not submitted: the commit is not on origin")
    if len(forms) > ob_lane.MAX_ACTIVE:
        forms = forms[(a.half - 1) * 4:a.half * 4]
    active = ob_lane.active_tests()
    problems = ob_lane.lane_problems(active)
    if len(active) + len(forms) > ob_lane.MAX_ACTIVE:
        problems.append(f"{len(active)} tests are open and this adds {len(forms)} (limit {ob_lane.MAX_ACTIVE})")
    if problems:
        raise SystemExit("not submitted: " + "; ".join(problems))
    for f in forms:
        print(ob_lane.submit(f))


def cmd_analyse(config, a):
    records = json.load(open(a.rows)) if a.rows else [ob_lane.test_info(i) for i in a.tests]
    if len({t["id"] for t in records}) != len(records):
        raise SystemExit("the same test is listed twice")
    rows, wrong = [], []
    for t in records:
        try:
            rows.append(row_from_record(config, t))
        except ValueError as e:
            wrong.append(str(e))
    if wrong:
        raise SystemExit("not analysed:\n  " + "\n  ".join(wrong))
    # Only the hold block keeps a change ON on both sides; a dropped change is off on both.
    pairs = [tuple(config["suspect"])] if any(x[i] and y[i] for x, y, _ in rows for i in range(4)) else []
    r = fit(rows, pairs)
    print(f"{r['games']} games in {len(rows)} tests")
    zs = agreement(config["changes"], r)[0] if config["kind"] == "calibration" else [None] * 4
    for c, e, s, z in zip(config["changes"], r["effect"], r["se"], zs):
        line = f"  {c['name']:18s} {e:+6.1f} [{e - Z95 * s:+.1f}, {e + Z95 * s:+.1f}]"
        if z is not None:
            line += f"   earlier {c['earlier'][0]:+.1f} ±{c['earlier'][1]:.1f}, {z:+.1f} standard errors apart"
        elif len(rows) >= 8 and e > config["rule"]["drop_after_block_1"]:
            line += f"   {batch_verdict(config['rule'], e)}"
        elif e <= config["rule"]["drop_after_block_1"]:
            line += "   drop: leave it off in later blocks"
        print(line)
    for (i, j), e, s in zip(pairs, r["effect"][4:], r["se"][4:]):
        names = f"{config['changes'][i]['name']} x {config['changes'][j]['name']}"
        print(f"  interaction {names} {e:+.1f} [{e - Z95 * s:+.1f}, {e + Z95 * s:+.1f}]")
    se = math.sqrt(sum(r["cov"][i][j] for i in range(4) for j in range(4)))
    total = sum(r["effect"][:4])
    print(f"  all four together  {total:+6.1f} [{total - Z95 * se:+.1f}, {total + Z95 * se:+.1f}]")
    print(f"  misfit chi-square {r['misfit']:.1f} on {r['df']} degrees of freedom, p {r['p_fit']:.3f}")
    if config["kind"] == "calibration":
        if len(rows) < 8:
            print("no verdict before both blocks are in")
            return
        ok, why = calibration_verdict(config, r)
        print("CALIBRATION PASSED" if ok else "CALIBRATION FAILED: " + "; ".join(why))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("plan")
    p.add_argument("--block", choices=("1", "2", "hold"), default="1")
    p.add_argument("--half", type=int, choices=(1, 2), default=1, help="hold block: which four of its eight tests")
    p.add_argument("--drop", action="append", default=[], metavar="NAME", help="leave this change off on both sides")
    p.add_argument("--submit", action="store_true", help="really create the tests")
    q = sub.add_parser("analyse")
    q.add_argument("--rows")
    s = sub.add_parser("simulate")
    s.add_argument("--reps", type=int, default=2000)
    s.add_argument("--seed", type=int, default=1)
    for x in (p, q, s):
        x.add_argument("config")
    q.add_argument("tests", nargs="*", type=int)
    a = ap.parse_args()
    config = json.load(open(a.config))
    {"plan": cmd_plan, "analyse": cmd_analyse, "simulate": cmd_simulate}[a.cmd](config, a)


if __name__ == "__main__":
    main()
