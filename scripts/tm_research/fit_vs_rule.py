#!/usr/bin/env python3
"""Learned stopping models against the shipped 25% clock rule, with an oracle bound and power counts.

Train/calibrate on one trace set, test on an independent set (disjoint openings). Every policy is
calibrated to the same mean held-out spend as the current rule (budget scale only), and its loss
change is reported against both the current rule and the 25% clock rule, bootstrapped by opening.
"""
import argparse, math, random, statistics
from pathlib import Path
from fit_clock import load_turns, fit, replay_position, gap


def interval(test, losses, baseline, seed=19, reps=2000):
    groups = {}
    for (trace, _), a, b in zip(test, losses, baseline):
        groups.setdefault(trace["opening"], []).append(a - b)
    agg = [(sum(g), len(g)) for g in groups.values()]
    rng = random.Random(seed)
    est = sorted(sum(t) / sum(c) for t, c in (zip(*rng.choices(agg, k=len(agg))) for _ in range(reps)))
    return est[int(0.025 * reps)], est[int(0.975 * reps) - 1]


def run(test, factor, scale):
    out = [replay_position(trace, rows, scale, factor) for trace, rows in test]
    return [c for c, _ in out], [l for _, l in out]


def matched(test, factor, target):
    grid = [0.40 + i * 0.005 for i in range(321)]
    best = min(grid, key=lambda s: abs(statistics.mean(run(test, factor, s)[0]) - target))
    return best, run(test, factor, best)


def oracle(test, target):
    """Per-position stopping point chosen with hindsight, Lagrangian-matched to the mean spend."""
    def pick(lam):
        costs, losses = [], []
        for trace, rows in test:
            opts = [(row[4] + lam * row[3], row[3], row[4]) for row in rows if row[3] <= 3]
            _, c, l = min(opts)
            costs.append(c); losses.append(l)
        return costs, losses
    lo, hi = 0.0, 1.0
    for _ in range(60):
        mid = (lo + hi) / 2
        if statistics.mean(pick(mid)[0]) > target: lo = mid
        else: hi = mid
    return pick(hi)


def sensitive(test, lo=0.8, hi=1.25):
    """Turns whose stopping loss differs anywhere within a budget sweep around the current rule."""
    n = 0
    for trace, rows in test:
        vals = {replay_position(trace, rows, s, lambda *_: 1.0)[1] for s in [lo + i * (hi - lo) / 20 for i in range(21)]}
        n += len(vals) > 1
    return n


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--train", type=Path, nargs="+", required=True)
    p.add_argument("--test", type=Path, nargs="+", help="independent test set; default: half the training openings")
    p.add_argument("--extra-train", type=Path, nargs="*", default=[], help="training-only sets (openings shared with the test are dropped)")
    p.add_argument("--seeds", type=int, default=3)
    a = p.parse_args()
    train, test = [], []
    for f in a.train: train += load_turns(f, "loss")[0]
    if a.test:
        for f in a.test: test += load_turns(f, "loss")[0]
    else:
        opens = sorted({t["opening"] for t, _ in train}); random.Random(11).shuffle(opens)
        held = set(opens[: len(opens) // 2])
        test = [x for x in train if x[0]["opening"] in held]
        train = [x for x in train if x[0]["opening"] not in held]
    for f in a.extra_train: train += load_turns(f, "loss")[0]
    test_open = {t["opening"] for t, _ in test}
    train = [x for x in train if x[0]["opening"] not in test_open]
    print(f"train {len(train)} positions / {len({t['opening'] for t,_ in train})} openings; "
          f"test {len(test)} / {len(test_open)} openings")
    print(f"budget-sensitive test turns (loss changes within 0.8-1.25x budget): {sensitive(test)}")
    print(f"test turns with >1 reference move: {sum(len(t['reference_scores'])>1 for t,_ in test)}")
    one = lambda *_: 1.0
    cur_cost, cur_loss = run(test, one, 1.0)
    target = statistics.mean(cur_cost)
    rule = lambda trace, _: 1 + 0.25 * gap(trace)
    _, (rc, rl) = matched(test, rule, target)
    print(f"{'policy':34} {'spend':>6} {'loss':>9}  {'vs current 95%':>26}  {'vs 25% rule 95%':>26}  changed")
    def show(name, c, l):
        lo1, hi1 = interval(test, l, cur_loss); lo2, hi2 = interval(test, l, rl)
        ch = sum(abs(x - y) > 1e-9 for x, y in zip(l, rl))
        print(f"{name:34} {statistics.mean(c):6.3f} {statistics.mean(l):9.6f}  [{lo1:+.6f}, {hi1:+.6f}]  [{lo2:+.6f}, {hi2:+.6f}]  {ch}")
    show("current rule", cur_cost, cur_loss)
    show("25% clock rule (matched)", rc, rl)
    oc, ol = oracle(test, target)
    show("hindsight oracle (<= current spend)", oc, ol)
    # simple hand rules, each on top of the 25% rule, matched spend
    for k in (0.5, 1.0):
        f = lambda trace, row, k=k: (1 + k * (row[0][6] - 0.25)) * (1 + 0.25 * gap(trace))
        _, (c, l) = matched(test, f, target); show(f"runner-up share x{k} x rule", c, l)
        f = lambda trace, row, k=k: (1 + k * min(1, abs(row[0][4]) * 4)) * (1 + 0.25 * gap(trace))
        _, (c, l) = matched(test, f, target); show(f"score swing x{k} x rule", c, l)
    for hidden in (0, 8):
        for use_clock in (False, True):
            for seed in range(a.seeds if hidden else 1):
                inputs = (lambda row: row[0] + row[1]) if use_clock else (lambda row: row[0])
                ex = [(inputs(r), r[2]) for _, rows in train for r in rows if r[2] is not None]
                predict, sc = fit(ex, hidden, seed=7 + seed)
                center = statistics.mean(t for _, t in ex) / sc
                cache = {id(r): 1 + 0.3 * math.tanh(predict(inputs(r)) - center) for _, rows in test for r in rows}
                # the learned stop factor is combined with the 25% clock rule, as it would ship
                f = lambda trace, row: cache[id(row)] * (1 + 0.25 * gap(trace))
                _, (c, l) = matched(test, f, target)
                show(f"{'net8' if hidden else 'linear'} {'+clock' if use_clock else 'own'} s{seed} x rule", c, l)


if __name__ == "__main__":
    main()
