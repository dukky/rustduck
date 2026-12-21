#!/usr/bin/env python3
"""Offline studies of how many games a decision needs (stdlib only, plays no games).

    python3 scripts/fewer_games.py transfer                 # fixed-node screen vs timed result, history table
    python3 scripts/fewer_games.py funnel                   # is a fixed-node screen worth its games?
    python3 scripts/fewer_games.py factorial                # several toggles per match vs separate SPRTs
    python3 scripts/fewer_games.py extract --cand candidate shard-0.zip games.pgn > pairs.jsonl
    python3 scripts/fewer_games.py openings pairs.jsonl     # what openings / covariates could save

Nothing here accepts or rejects a change; the SPRT does. Findings of the first
run: docs/archive/fewer-games-2026-12-21.md.

Units: a "pair" is one opening played with both colours, scored 0..1. Effects
are logistic Elo. PAIR_SD is the standard deviation of one pair in Elo.
"""
import argparse
import collections
import json
import math
import os
import random
import re
import statistics
import sys
import zipfile

ELO_PER_SCORE = 1600 / math.log(10)     # d(Elo)/d(score) at 0.5
PAIR_SD = 125.0                         # STC pair, UHO book (pair variance 0.032)
Z95 = 1.959964
HERE = os.path.dirname(os.path.abspath(__file__))
TABLE = os.path.join(HERE, "..", "tests", "fixed-vs-timed.json")


# ---- shared statistics -------------------------------------------------------

def normal_logpdf(x, mean, var):
    return -0.5 * math.log(2 * math.pi * var) - (x - mean) ** 2 / (2 * var)


def upper_tail(threshold, mean, sd):
    """P(X > threshold) for X ~ N(mean, sd^2)."""
    return 0.5 * math.erfc((threshold - mean) / (sd * math.sqrt(2)))


def llr(mean, pairs, elo0, elo1, pair_var=PAIR_SD ** 2):
    """Gaussian SPRT log-likelihood ratio, as scripts/sprt.py but in Elo units."""
    return pairs * (elo1 - elo0) * (2 * mean - elo0 - elo1) / (2 * pair_var)


BOUND = math.log(0.95 / 0.05)


# ---- transfer: fixed nodes vs timed ------------------------------------------

def fit_population(results):
    """ML mean and sd of true effects, given [(elo, 95% half-width)]."""
    best = None
    for i in range(-40, 41):
        for j in range(1, 49):
            mu, sd = i * 0.25, j * 0.25
            ll = sum(normal_logpdf(x, mu, sd * sd + (h / Z95) ** 2) for x, h in results)
            if best is None or ll > best[0]:
                best = (ll, mu, sd)
    return best[1], best[2]


def transfer_posterior(rows, mu, sd, slopes=(1.0,)):
    """Posterior over (shift, slope, scatter) of timed = shift + slope * fixed + N(0, scatter^2).

    Conditions on the observed fixed-node result, so choosing candidates by
    that result does not bias it; mu/sd is the population of true fixed-node
    effects, which removes the winner's curse from each screen."""
    grid = []
    for d in range(-24, 17):
        for b in slopes:
            for w in range(16):
                shift, scatter = d * 0.5, 0.25 + 0.5 * w
                ll = -(shift / 8) ** 2 / 2 - (scatter / 5) ** 2 / 2 - ((b - 0.5) / 0.7) ** 2 / 2
                for r in rows:
                    f, vf = r["fixed"][0], (r["fixed"][1] / Z95) ** 2
                    t, vt = r["timed"][0], (r["timed"][1] / Z95) ** 2
                    k = sd * sd / (sd * sd + vf)
                    ll += normal_logpdf(t, shift + b * (mu + k * (f - mu)),
                                        b * b * sd * sd * (1 - k) + scatter ** 2 + vt)
                grid.append((ll, shift, b, scatter))
    top = max(g[0] for g in grid)
    total = sum(math.exp(g[0] - top) for g in grid)
    return [(math.exp(g[0] - top) / total,) + g[1:] for g in grid]


def quantiles(posterior, index, probs=(0.025, 0.5, 0.975)):
    mass = collections.Counter()
    for p in posterior:
        mass[p[index]] += p[0]
    out, acc = [], 0.0
    todo = list(probs)
    for value in sorted(mass):
        acc += mass[value]
        while todo and acc >= todo[0] - 1e-12:
            out.append(value)
            todo.pop(0)
    return out


def predict(posterior, mu, sd, fixed, half_width):
    """(mean, P(>0), P(>2)) of the true timed effect after a fixed-node result."""
    k = sd * sd / (sd * sd + (half_width / Z95) ** 2)
    m, v = mu + k * (fixed - mu), sd * sd * (1 - k)
    mean = p0 = p2 = 0.0
    for p, shift, b, scatter in posterior:
        c, s = shift + b * m, math.sqrt(b * b * v + scatter ** 2)
        mean += p * c
        p0 += p * upper_tail(0, c, s)
        p2 += p * upper_tail(2, c, s)
    return mean, p0, p2


def raw_gap(rows):
    """Inverse-variance mean of timed - fixed, its half-width, and Cochran's Q."""
    w = [1 / ((r["fixed"][1] / Z95) ** 2 + (r["timed"][1] / Z95) ** 2) for r in rows]
    d = [r["timed"][0] - r["fixed"][0] for r in rows]
    m = sum(a * b for a, b in zip(w, d)) / sum(w)
    return m, Z95 / math.sqrt(sum(w)), sum(a * (b - m) ** 2 for a, b in zip(w, d))


def cmd_transfer(a):
    data = json.load(open(a.table))
    rows = data["pairs"]
    for r in rows:
        print(f"{r['id']:32s} {r['group']:8s} {r['knodes']:4d}k {r['fixed'][0]:+7.1f} ±{r['fixed'][1]:4.1f}"
              f"  -> {r['timed'][0]:+7.1f} ±{r['timed'][1]:4.1f}  {r['tc']}")
    for g in ("search", "net", "slow net"):
        sel = [r for r in rows if r["group"] == g and not r.get("ablation")]
        m, h, q = raw_gap(sel)
        same = sum((r["fixed"][0] > 0) == (r["timed"][0] > 0) for r in sel)
        print(f"\n{g}: {len(sel)} pairs, raw timed - fixed {m:+.1f} ±{h:.1f} (Q {q:.1f} on {len(sel) - 1}), same sign {same}")
    search = [r for r in rows if r["group"] == "search" and not r.get("ablation")]
    mu, sd = fit_population([r["fixed"] for r in search] + data["other_fixed_screens"])
    print(f"\ntrue fixed-node effects of screened search ideas: mean {mu:+.2f}, sd {sd:.2f}")
    for label, slopes in (("slope 1", (1.0,)), ("slope free", [i * 0.1 for i in range(-10, 21)])):
        post = transfer_posterior(search, mu, sd, slopes)
        lo, mid, hi = quantiles(post, 1)
        s = quantiles(post, 3)
        b = quantiles(post, 2)
        print(f"{label}: shift {mid:+.1f} [{lo:+.1f}, {hi:+.1f}], slope {b[1]:.1f} [{b[0]:.1f}, {b[2]:.1f}], "
              f"scatter {s[1]:.1f} [{s[0]:.1f}, {s[2]:.1f}]")
        for f, hw in ((0, 5.6), (6, 5.6), (10, 7.9)):
            m, p0, p2 = predict(post, mu, sd, f, hw)
            print(f"   fixed {f:+d} ±{hw}: timed {m:+.1f}, P(>0) {p0:.2f}, P(>2) {p2:.2f}")
    for tc in ("10+0.1", "60+0.6"):
        sel = [r for r in search if r["tc"] == tc]
        m, h, _ = raw_gap(sel)
        lo, mid, hi = quantiles(transfer_posterior(sel, mu, sd), 1)
        print(f"timed at {tc} only ({len(sel)}): raw gap {m:+.1f} ±{h:.1f}, shift {mid:+.1f} [{lo:+.1f}, {hi:+.1f}]")
    print("\ntimed results of search candidates by whether a fixed-node screen came first (mean, sd of true effects):")
    for name in ("screened", "unscreened"):
        xs = data["timed_search"][name]
        print(f"  {name:10s} n={len(xs):3d}  mean {fit_population(xs)[0]:+.2f}  sd {fit_population(xs)[1]:.2f}")


# ---- funnel: does a screen pay? ----------------------------------------------

def sprt_run(rng, effect, elo0, elo1, max_games, batch_pairs=96, pair_sd=PAIR_SD):
    """(accepted, games). Reaching the cap undecided is a rejection."""
    n, total = 0, 0.0
    step_sd = pair_sd * math.sqrt(batch_pairs)
    while 2 * n < max_games:
        n += batch_pairs
        total += rng.gauss(effect * batch_pairs, step_sd)
        x = llr(total / n, n, elo0, elo1, pair_sd ** 2)
        if x >= BOUND:
            return True, 2 * n
        if x <= -BOUND:
            return False, 2 * n
    return False, 2 * n


def funnel(rng, reps, rho, screen_games, threshold, cost, prior=(-0.5, 3.5), fixed=(0.5, 3.25),
           bounds=(0, 3), cap=52416):
    """Accepted true timed Elo per 100k game-equivalents, with a standard error (ratio estimate)."""
    gains, costs = [], []
    for _ in range(reps):
        z = rng.gauss(0, 1)
        timed = prior[0] + prior[1] * z
        c = g = 0.0
        go = True
        if screen_games:
            true_fixed = fixed[0] + fixed[1] * (rho * z + math.sqrt(1 - rho * rho) * rng.gauss(0, 1))
            c += screen_games * cost
            go = rng.gauss(true_fixed, PAIR_SD / math.sqrt(screen_games / 2)) > threshold
        if go:
            ok, n = sprt_run(rng, timed, *bounds, cap)
            c += n
            g = timed if ok else 0.0
        gains.append(g)
        costs.append(c)
    ratio = sum(gains) / sum(costs)
    resid = [g - ratio * c for g, c in zip(gains, costs)]
    se = statistics.pstdev(resid) * math.sqrt(reps) / sum(costs)
    return 1e5 * ratio, 1e5 * se, sum(gains) / reps, sum(costs) / reps


def cmd_funnel(a):
    print("Elo banked per 100k game-equivalents (±95%); Elo and games per idea")
    for bounds, cap in (((0, 3), 52416), ((0, 5), 20160)):
        print(f"\nSPRT {list(bounds)}, cap {cap}")
        base = funnel(random.Random(a.seed), a.reps, 0, 0, 0, 0, bounds=bounds, cap=cap)
        print(f"  straight to timed SPRT              {base[0]:5.2f} ±{Z95 * base[1]:.2f}   {base[2]:.2f} Elo, {base[3]:6.0f} games")
        for label, cost, games in (("200k nodes, 2,000 games", 1.0, 2000), ("200k nodes, 4,000 games", 1.0, 4000),
                                   ("25k nodes, 2,000 games", 0.125, 2000), ("25k nodes, 8,000 games", 0.125, 8000)):
            for rho in (0.0, 0.35, 0.7, 1.0):
                best = max((funnel(random.Random(a.seed), a.reps // 4, rho, games, t, cost, bounds=bounds, cap=cap)[0], t)
                           for t in (-6, -4, -2, 0, 2, 4))
                r = funnel(random.Random(a.seed + 1), a.reps, rho, games, best[1], cost, bounds=bounds, cap=cap)
                print(f"  {label:24s} corr {rho:.2f} > {best[1]:+d}  {r[0]:5.2f} ±{Z95 * r[1]:.2f}   "
                      f"{r[2]:.2f} Elo, {r[3]:6.0f} games  ({100 * (r[0] / base[0] - 1):+.0f}%)")


# ---- factorial testing ---------------------------------------------------------

# Variance of one toggle's effect estimate from n pairs, in units of (pair variance / n).
# "complement": A has a random half of the toggles, B has exactly the other half.
# There a pairwise interaction I(i,j) adds I/2 to both effects and nothing else (x_i x_j minus
# (1-x_i)(1-x_j) is linear), so each effect is the toggle's average over the others on and off.
# "independent": A and B each draw their own random half. "vs-main": A draws, B has none.
DESIGN_VARIANCE = {"complement": 1.0, "independent": 2.0, "vs-main": 4.0}


def draw_problem(rng, k, effects, interaction_sd, interaction_mean=0.0):
    if effects == "uniform":
        e = [rng.uniform(0, 5) for _ in range(k)]
    elif effects == "queue":
        e = [rng.gauss(-0.5, 3.5) for _ in range(k)]
    else:
        e = [float(effects)] * k
    inter = [[0.0] * k for _ in range(k)]
    for i in range(k):
        for j in range(i):
            inter[i][j] = inter[j][i] = rng.gauss(interaction_mean, interaction_sd)
    return e, inter


def run_separate(rng, e, inter, bounds, cap):
    accepted, games = [], 0
    for j in range(len(e)):
        ok, n = sprt_run(rng, e[j] + sum(inter[i][j] for i in accepted), *bounds, cap)
        games += n
        if ok:
            accepted.append(j)
    return accepted, games


def run_factorial(rng, e, inter, bounds, cap, design="complement", batch_pairs=96):
    """One match. Each toggle has its own SPRT on its contrast; once decided it is
    fixed for both sides (on if accepted, off if rejected) and the rest go on."""
    k = len(e)
    var = DESIGN_VARIANCE[design] * PAIR_SD ** 2
    active, accepted = set(range(k)), []
    total, n = [0.0] * k, 0
    while active and 2 * n < cap:
        n += batch_pairs
        for j in active:
            # the others are on for half the pairs, accepted ones for all
            m = e[j] + sum(inter[i][j] for i in accepted) + 0.5 * sum(inter[i][j] for i in active if i != j)
            total[j] += rng.gauss(m * batch_pairs, math.sqrt(var * batch_pairs))
        for j in sorted(active):
            x = llr(total[j] / n, n, *bounds, var)
            if x >= BOUND or x <= -BOUND:
                active.discard(j)
                if x > 0:
                    accepted.append(j)
    return accepted, 2 * n


def stack_value(accepted, e, inter):
    return sum(e[j] for j in accepted) + sum(inter[i][j] for i in accepted for j in accepted if i < j)


def compare_designs(seed, reps, k, effects, interaction_sd, bounds=(0, 3), cap=52416, design="complement",
                    interaction_mean=0.0):
    """Totals per arm: games, accepts, correct accepts, false accepts, bad ideas, good ideas, Elo."""
    out = {}
    for arm in ("separate", "factorial"):
        rng, tot = random.Random(seed), collections.Counter()
        problems = random.Random(seed + 1)
        for _ in range(reps):
            e, inter = draw_problem(problems, k, effects, interaction_sd, interaction_mean)
            if arm == "separate":
                acc, games = run_separate(rng, e, inter, bounds, cap)
            else:
                acc, games = run_factorial(rng, e, inter, bounds, cap, design)
            tot["games"] += games
            tot["elo"] += stack_value(acc, e, inter)
            for j in range(k):
                # what the toggle is worth on top of everything else that was accepted
                worth = e[j] + sum(inter[i][j] for i in acc if i != j)
                tot["bad" if worth <= 0 else "good"] += 1
                if j in acc:
                    tot["accepts"] += 1
                    tot["false" if worth <= 0 else "correct"] += 1
        out[arm] = tot
    return out


def cmd_factorial(a):
    print("games per correct accept; share of accepts that are not gains; Elo per 100k games")
    for effects in ("uniform", "queue"):
        for k in (4, 6, 8):
            for mean, sd in ((0.0, 0.0), (0.0, 1.0), (-0.5, 1.0), (-1.0, 1.0), (0.0, 3.0)):
                r = compare_designs(a.seed, a.reps, k, effects, sd, interaction_mean=mean)
                s, f = r["separate"], r["factorial"]
                gc = [x["games"] / max(1, x["correct"]) for x in (s, f)]
                fa = [100 * x["false"] / max(1, x["accepts"]) for x in (s, f)]
                fr = [100 * x["false"] / max(1, x["bad"]) for x in (s, f)]
                el = [1e5 * x["elo"] / x["games"] for x in (s, f)]
                print(f"{effects:8s} k={k} interactions {mean:+.1f} sd {sd:.0f}: games/correct {gc[0]:7.0f} -> {gc[1]:6.0f} "
                      f"({100 * (gc[1] / gc[0] - 1):+.0f}%)  wrong accepts {fa[0]:.1f}% -> {fa[1]:.1f}%  "
                      f"bad ideas accepted {fr[0]:.1f}% -> {fr[1]:.1f}%  Elo/100k {el[0]:.1f} -> {el[1]:.1f}")
    print("\nall toggles worth 0 (false-accept rate), then k = 6 by design, queue-like effects, interaction sd 1:")
    r = compare_designs(a.seed, a.reps, 6, 0, 0.0)
    print("  true 0:", {arm: f"{100 * t['accepts'] / (6 * a.reps):.1f}%" for arm, t in r.items()})
    for design in DESIGN_VARIANCE:
        r = compare_designs(a.seed, a.reps, 6, "queue", 1.0, design=design)
        gc = [t["games"] / max(1, t["correct"]) for t in (r["separate"], r["factorial"])]
        print(f"  {design:12s} games/correct {gc[0]:.0f} -> {gc[1]:.0f} ({100 * (gc[1] / gc[0] - 1):+.0f}%)")


# ---- openings: read games -------------------------------------------------------

RESULT = {"1-0": 1.0, "0-1": 0.0, "1/2-1/2": 0.5}
MOVE_RE = re.compile(r"\{([+-]?(?:\d+\.\d+|[M#]\d+))/\d+ ([\d.]+)s")


def parse_games(text):
    """Yield (headers, [(eval from the mover's view in pawns, seconds)])."""
    for block in re.split(r"(?=^\[Event )", text, flags=re.M):
        h = dict(re.findall(r'^\[(\w+) "([^"]*)"\]', block, flags=re.M))
        if h.get("Result") not in RESULT or "FEN" not in h or h.get("Termination") in ("unterminated", "abandoned"):
            continue
        moves = []
        for score, sec in MOVE_RE.findall(block):
            if "M" in score or "#" in score:
                value = -99.0 if score[0] == "-" else 99.0
            else:
                value = float(score)
            moves.append((value, float(sec)))
        yield h, moves


def pair_games(text, cand):
    """Yield one record per complete colour-swapped pair."""
    byround = collections.defaultdict(dict)
    for h, moves in parse_games(text):
        byround[(h.get("Round"), h["FEN"])][h["White"] == cand] = (h, moves)
    for (_, fen), g in byround.items():
        if len(g) != 2:
            continue
        white_to_move = fen.split()[1] == "w"
        evals, seconds, plies = [], 0.0, 0
        for _, moves in g.values():
            first = [v if (i % 2 == 0) == white_to_move else -v for i, (v, _) in enumerate(moves[:2])]
            evals += [max(-15.0, min(15.0, v)) for v in first]
            seconds += sum(t for _, t in moves)
            plies += len(moves)
        if not evals:
            continue
        a, b = RESULT[g[True][0]["Result"]], 1 - RESULT[g[False][0]["Result"]]
        yield {"fen": fen, "games": [a, b], "eval": round(sum(evals) / len(evals), 3),
               "plies": plies, "seconds": round(seconds, 1)}


def read_texts(path):
    if path.endswith(".zip"):
        with zipfile.ZipFile(path) as z:
            for name in z.namelist():
                if name.endswith(".pgn"):
                    yield z.read(name).decode("utf-8", "replace")
    else:
        with open(path, encoding="utf-8", errors="replace") as fh:
            yield fh.read()


def cmd_extract(a):
    for path in a.files:
        for text in read_texts(path):
            for p in pair_games(text, a.cand):
                p["test"] = a.test or os.path.basename(path)
                print(json.dumps(p))


# ---- openings: what could be saved -----------------------------------------------

def covariates(p):
    """Things known before the pair is played (the first evals stand in for a book eval)."""
    board, stm, castling = p["fen"].split()[:3]
    e = p["eval"]
    return [1.0, e, abs(e), e * e, 1.0 if stm == "w" else 0.0, sum(c.isalpha() for c in board) / 32,
            sum(c in "qQ" for c in board) / 2, (0 if castling == "-" else len(castling)) / 4]


def solve(a, b):
    """Gaussian elimination with a small ridge for collinear columns."""
    n = len(b)
    m = [[a[i][j] + (1e-6 * (1 + a[i][i]) if i == j else 0) for j in range(n)] + [b[i]] for i in range(n)]
    for i in range(n):
        p = max(range(i, n), key=lambda r: abs(m[r][i]))
        m[i], m[p] = m[p], m[i]
        for r in range(n):
            if r != i:
                f = m[r][i] / m[i][i]
                m[r] = [x - f * y for x, y in zip(m[r], m[i])]
    return [m[i][n] / m[i][i] for i in range(n)]


def normal_equations(xs, ys):
    n = len(xs[0])
    a = [[0.0] * n for _ in range(n)]
    b = [0.0] * n
    for x, y in zip(xs, ys):
        for i in range(n):
            b[i] += x[i] * y
            for j in range(n):
                a[i][j] += x[i] * x[j]
    return a, b


def heldout_reduction(groups, train, test, target):
    """Share of the target's variance the covariates explain on tests they were not fitted on.
    groups: test name -> pairs; train, test: lists of names. Returns one value per call."""
    parts = []
    for t in train:
        xs = [covariates(p) for p in groups[t]]
        parts.append(normal_equations(xs, [target(p) for p in groups[t]]))
    n = len(parts[0][1])
    a = [[sum(m[i][j] for m, _ in parts) for j in range(n)] for i in range(n)]
    beta = solve(a, [sum(v[i] for _, v in parts) for i in range(n)])
    held = [p for t in test for p in groups[t]]
    ys = [target(p) for p in held]
    res = [y - sum(b * x for b, x in zip(beta, covariates(p))) for p, y in zip(held, ys)]
    return 1 - statistics.pvariance(res) / statistics.pvariance(ys)


def pair_score(p):
    return sum(p["games"]) / 2


EDGES = (0.9, 1.1, 1.3, 1.5)


def bucket(p):
    return sum(abs(p["eval"]) >= x for x in EDGES)


def bucket_stats(pairs, effect):
    """Per eval bucket: count, variance, and effect relative to each test's overall effect.
    Tests are weighted by their own effect squared, so tests near zero add no noise."""
    out = {}
    for b in range(len(EDGES) + 1):
        sel = [p for p in pairs if bucket(p) == b]
        num = sum(effect[p["test"]] * ELO_PER_SCORE * (pair_score(p) - 0.5) for p in sel)
        den = sum(effect[p["test"]] ** 2 for p in sel)
        var = ELO_PER_SCORE ** 2 * sum((pair_score(p) - 0.5) ** 2 for p in sel) / max(1, len(sel))
        out[b] = (len(sel), var, num / den if den else 0.0, math.sqrt(var / den) if den else math.inf)
    return out


def weighted_information(weights, stats):
    """Information per pair of a weighted match relative to counting every pair equally."""
    def info(w):
        num = sum(n * w[b] * rel for b, (n, _, rel, _) in stats.items())
        den = sum(n * w[b] ** 2 * var for b, (n, var, _, _) in stats.items())
        return num * num / den
    return info(weights) / info({b: 1.0 for b in stats})


def cmd_openings(a):
    pairs = [json.loads(line) for path in a.files for line in open(path)]
    bytest = collections.defaultdict(list)
    for p in pairs:
        bytest[p["test"]].append(p)
    fens = collections.Counter(p["fen"] for p in pairs)
    print(f"{len(pairs)} pairs, {len(bytest)} tests, {len(fens)} openings, "
          f"{100 * sum(c for c in fens.values() if c > 1) / len(pairs):.1f}% of pairs on a repeated opening")
    game_var = statistics.pvariance([g for p in pairs for g in p["games"]])
    pair_var = statistics.pvariance([pair_score(p) for p in pairs])
    print(f"pair variance {pair_var:.4f} (sd {ELO_PER_SCORE * math.sqrt(pair_var):.0f} Elo); treating games as independent "
          f"gives {game_var / 2:.4f}: the pentanomial needs {100 * (1 - 2 * pair_var / game_var):.0f}% fewer games")

    seen, first, second = {}, [], []
    for p in pairs:
        old = seen.setdefault(p["fen"], p)
        if old["test"] != p["test"]:
            first.append(old)
            second.append(p)
    if len(first) > 100:
        for name, f in (("pair score", pair_score), ("candidate's white game", lambda p: p["games"][0])):
            r = statistics.correlation([f(p) for p in first], [f(p) for p in second])
            print(f"same opening in two tests ({len(first)}), {name}: correlation {r:+.3f} ±{Z95 / math.sqrt(len(first)):.3f}")

    rng = random.Random(a.seed)
    names = sorted(bytest)
    gains, single = [], []
    for _ in range(max(2, a.splits // 20)):
        rng.shuffle(names)
        gains.append(heldout_reduction(bytest, names[::2], names[1::2], pair_score))
        single.append(heldout_reduction(bytest, names[::2], names[1::2], lambda p: p["games"][0]))
    q = lambda v: (statistics.median(v), min(v), max(v))
    print("held-out variance explained by opening covariates (median, range over test splits):")
    print("  pair score        %.3f%% [%.3f, %.3f]" % tuple(100 * x for x in q(gains)))
    print("  one unpaired game %.1f%% [%.1f, %.1f]" % tuple(100 * x for x in q(single)))

    effect = {t: ELO_PER_SCORE * (statistics.fmean(map(pair_score, v)) - 0.5) for t, v in bytest.items()}
    se = {t: PAIR_SD / math.sqrt(len(v)) for t, v in bytest.items()}
    strong = [t for t in names if abs(effect[t]) > a.min_z * se[t]]
    sel = [p for t in strong for p in bytest[t]]
    print(f"\neval bucket, all pairs' variance, effect relative to the test's own ({len(strong)} clear results, {len(sel)} pairs)")
    s_all, s_strong = bucket_stats([dict(p) for p in pairs], effect), bucket_stats(sel, effect)
    edges = ("0",) + tuple(map(str, EDGES)) + ("up",)
    for b, (n, var, _, _) in s_all.items():
        _, _, rel, rse = s_strong[b]
        same = [p["games"] for p in pairs if bucket(p) == b]
        dead = sum(g == [0.5, 0.5] for g in same) / max(1, n)
        lop = sum(sorted(g) == [0.0, 1.0] for g in same) / max(1, n)
        print(f"  |eval| {edges[b]:>3}-{edges[b + 1]:<3} {100 * n / len(pairs):5.1f}%  var {var / PAIR_SD ** 2:.2f}  "
              f"effect x{rel:.2f} ±{Z95 * rse:.2f}  two draws {100 * dead:.0f}%  one win each {100 * lop:.0f}%")
    ratios = []
    for _ in range(a.splits):
        halves = ([], [])
        for p in sel:
            halves[rng.random() < 0.5].append(p)
        fit, check = (bucket_stats(h, effect) for h in halves)
        w = {b: max(0.0, rel) / var if n else 0.0 for b, (n, var, rel, _) in fit.items()}
        ratios.append(weighted_information(w, check))
    ratios.sort()
    print(f"held-out information of the best bucket weights vs equal weights: x{statistics.median(ratios):.3f} "
          f"[{ratios[int(0.025 * len(ratios))]:.3f}, {ratios[int(0.975 * len(ratios))]:.3f}] (1 = no saving)")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("transfer")
    p.add_argument("--table", default=TABLE)
    p.set_defaults(run=cmd_transfer)
    for name, run, reps in (("funnel", cmd_funnel, 8000), ("factorial", cmd_factorial, 1500)):
        p = sub.add_parser(name)
        p.add_argument("--reps", type=int, default=reps)
        p.add_argument("--seed", type=int, default=1)
        p.set_defaults(run=run)
    p = sub.add_parser("extract")
    p.add_argument("--cand", required=True, help="PGN name of the candidate")
    p.add_argument("--test", help="test name to store (default: the file name)")
    p.add_argument("files", nargs="+")
    p.set_defaults(run=cmd_extract)
    p = sub.add_parser("openings")
    p.add_argument("files", nargs="+")
    p.add_argument("--splits", type=int, default=200)
    p.add_argument("--min-z", type=float, default=2.5)
    p.add_argument("--seed", type=int, default=1)
    p.set_defaults(run=cmd_openings)
    a = ap.parse_args()
    a.run(a)


if __name__ == "__main__":
    main()
