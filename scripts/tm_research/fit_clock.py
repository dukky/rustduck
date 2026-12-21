#!/usr/bin/env python3
"""Compare linear and small time-management models on held-out openings."""

import argparse
import json
import math
import random
import statistics
from pathlib import Path

from clock_history import make_features as history_features, remaining_clock_features


def utility(score):
    return (1 + math.tanh(score / 400)) / 2


def gap(trace):
    horizon = trace.get("moves_to_go", 0) or 20
    own = trace["own_ms"] + horizon * trace["inc_ms"]
    opponent = trace["opponent_ms"] + horizon * trace["inc_ms"]
    return (own - opponent) / max(1, own + opponent)


def decisions(trace, target_kind, history_grid=False):
    steps = trace["iterations"]
    values = {move: utility(score) for move, score in trace["reference_scores"].items()}
    if not values:
        return []
    best = max(values.values())
    budget = trace["budget"]
    phase = sum(c.lower() in "nbrq" for c in trace["fen"].split()[0])
    result = []
    history = history_features(trace) if history_grid else ([], [])
    normalized_clock = remaining_clock_features(trace) if history_grid else None
    for i, step in enumerate(steps):
        if step["move"] not in values or step["nodes"] < budget / 8:
            continue
        previous = steps[i - 1] if i else step
        relative_nodes = step["nodes"] / budget
        shrink = [1.5, 1.2, 1.0, 0.85, 0.70][min(step["stable"], 4)]
        if step["depth"] >= 4 and step["score"] < previous["score"] - 40:
            shrink *= 1.25
        if step["depth"] >= 8:
            shrink *= max(0, 175 - step["share"] // 10) * 75 // 100 / 100
        score = step["score"]
        value = values[step["move"]]
        gain = None
        if i + 1 < len(steps) and steps[i + 1]["move"] in values:
            gain = values[steps[i + 1]["move"]] - value
        if target_kind == "gain":
            target = gain
        elif target_kind == "loss":
            target = best - value
        else:
            target = float(step["move"] != steps[-1]["move"])
        features = [
            math.log(relative_nodes), step["depth"], min(8, step["stable"]),
            math.tanh(score / 400), math.tanh((score - previous["score"]) / 400),
            step["share"] / 1000, step["runner_up"] / 1000, phase, trace["ply"],
            math.log(step["nodes"] / max(1, previous["nodes"])),
            math.log1p(trace["own_ms"]), math.log1p(trace["inc_ms"]),
        ]
        clock_features = [math.log1p(trace["opponent_ms"]), gap(trace)]
        result.append((features, clock_features, target, relative_nodes, best - value, shrink, history, normalized_clock))
    return result


def fit(examples, hidden, seed):
    """Standardized linear fit or one tanh layer with a linear output, plain SGD."""
    rng = random.Random(seed)
    columns = list(zip(*(features for features, _ in examples)))
    mean = [statistics.mean(column) for column in columns]
    scale = [max(1e-6, statistics.pstdev(column)) for column in columns]
    target_scale = max(1e-6, statistics.pstdev(target for _, target in examples))

    def standardize(features):
        return [max(-5, min(5, (x - m) / s)) for x, m, s in zip(features, mean, scale)] + [1.0]

    rows = [(standardize(x), y / target_scale) for x, y in examples]
    width = len(rows[0][0])
    inner = [[rng.uniform(-0.2, 0.2) for _ in range(width)] for _ in range(hidden)]
    weights = [0.0] * (hidden + 1 if hidden else width)

    def activate(x):
        if not hidden:
            return x
        return [math.tanh(sum(w * a for w, a in zip(unit, x))) for unit in inner] + [1.0]

    for epoch in range(20):
        rng.shuffle(rows)
        rate = 0.006 / (1 + epoch / 5)
        for x, target in rows:
            active = activate(x)
            error = sum(w * a for w, a in zip(weights, active)) - target
            error = max(-10, min(10, error))
            for j, unit in enumerate(inner):
                delta = error * weights[j] * (1 - active[j] ** 2)
                for k, item in enumerate(x):
                    unit[k] -= rate * (delta * item + 0.003 * unit[k])
            for j, item in enumerate(active):
                weights[j] -= rate * (error * item + 0.003 * weights[j])

    def predict(features):
        return sum(w * a for w, a in zip(weights, activate(standardize(features))))

    return predict, target_scale


def replay_position(trace, rows, scale, target_factor):
    """Replay soft stopping at completed depths with a nominal 3x hard budget."""
    last_loss = rows[0][4]
    hard = 3 * scale
    spend = hard
    for row in rows:
        _, _, _, used, current_loss, shrink, _, _ = row
        if used > hard:
            break
        last_loss = current_loss
        if used >= scale * shrink * target_factor(trace, row):
            spend = used
            break
    return spend, last_loss


def replay(turns, scale, target_factor):
    outcomes = [replay_position(trace, rows, scale, target_factor) for trace, rows in turns]
    cost, loss = zip(*outcomes)
    return statistics.mean(cost), statistics.mean(loss)


def loss_interval(turns, losses, baseline):
    groups = {}
    for (trace, _), loss, control in zip(turns, losses, baseline):
        groups.setdefault(trace["opening"], []).append(loss - control)
    aggregates = [(sum(group), len(group)) for group in groups.values()]
    rng = random.Random(19)
    estimates = []
    for _ in range(1000):
        total, count = zip(*rng.choices(aggregates, k=len(aggregates)))
        estimates.append(sum(total) / sum(count))
    estimates.sort()
    return estimates[25], estimates[974]



def load_turns(path, target_kind, history_grid=False):
    with path.open() as source:
        traces = [json.loads(line) for line in source]
    turns = [(trace, decisions(trace, target_kind, history_grid)) for trace in traces]
    return [(trace, rows) for trace, rows in turns if len(rows) >= 2], len(traces)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", type=Path)
    parser.add_argument("--fit-seed", type=int, default=7)
    parser.add_argument("--test-traces", type=Path, help="independent test corpus; shared openings are excluded from training")
    parser.add_argument("--match-test-spend", action="store_true",
                        help="budget-only sensitivity check using test inputs to match mean spend")
    parser.add_argument("--target", choices=("gain", "loss", "change"), default="gain",
                        help="one-iteration gain, stopping loss, or eventual best-move change")
    grid = parser.add_mutually_exclusive_group()
    grid.add_argument("--history-grid", action="store_true",
                        help="compare current inputs, whole-game summaries and eight-move sequences")
    grid.add_argument("--normalized-grid", action="store_true",
                        help="try remaining-clock fractions and focus training near the soft stop")
    args = parser.parse_args()
    use_history = args.history_grid or args.normalized_grid
    turns, trace_count = load_turns(args.traces, args.target, use_history)
    if args.test_traces:
        test, test_count = load_turns(args.test_traces, args.target, use_history)
        test_openings = {trace["opening"] for trace, _ in test}
        before = len(turns)
        turns = [(trace, rows) for trace, rows in turns if trace["opening"] not in test_openings]
        print(f"external test usable {len(test)}/{test_count}; "
              f"removed {before - len(turns)} overlapping training positions")
    else:
        test = []
        test_openings = set()

    openings = sorted({trace["opening"] for trace, _ in turns})
    if len(openings) < 5:
        parser.error("need at least five distinct training openings with usable traces")
    random.Random(7).shuffle(openings)
    reserve = max(1, len(openings) // 5)
    if args.test_traces:
        calibration_openings = set(openings[:reserve])
    else:
        test_openings = set(openings[:reserve])
        calibration_openings = set(openings[reserve:2 * reserve])
        test = [turn for turn in turns if turn[0]["opening"] in test_openings]
    if not test:
        parser.error("no usable test positions")
    calibration = [turn for turn in turns if turn[0]["opening"] in calibration_openings]
    train = [turn for turn in turns if turn[0]["opening"] not in test_openings | calibration_openings]
    print(f"prediction target: {args.target}")
    print(f"source usable positions {len(turns)}/{trace_count}, openings {len(openings)}; "
          f"train/calibration/test {len(train)}/{len(calibration)}/{len(test)}")
    print(f"positions with multiple reference moves {sum(len(t['reference_scores']) > 1 for t, _ in turns)}")
    divergence = [100 * abs(0.25 * gap(trace)) for trace, _ in test]
    print(f"held-out clock rule absolute soft shift: median {statistics.median(divergence):.2f}%, "
          f"max {max(divergence):.2f}% before caps")
    print("policy                                           scale  test spend/T  test loss  label RMSE    loss delta 95%          changed")
    def no_change(trace, row):
        return 1.0

    budget_set = test if args.match_test_spend else calibration
    scale_source = "test" if args.match_test_spend else "cal"
    target_cost, _ = replay(budget_set, 1, no_change)
    print(f"budget scale selected on {scale_source} spend only")
    control_losses = [replay_position(trace, rows, 1, no_change)[1] for trace, rows in test]

    def report(name, factor, error=None, tune=True, comparison=None):
        evaluated = {id(row): factor(trace, row) for trace, rows in budget_set + test for row in rows}
        factor = lambda _, row: evaluated[id(row)]
        scale = min(
            (0.60 + i * 0.01 for i in range(71)),
            key=lambda value: abs(replay(budget_set, value, factor)[0] - target_cost),
        ) if tune else 1.0
        outcomes = [replay_position(trace, rows, scale, factor) for trace, rows in test]
        costs, losses = zip(*outcomes)
        cost, loss = statistics.mean(costs), statistics.mean(losses)
        rmse = f"{error:.6f}" if error is not None else "-"
        lo, hi = loss_interval(test, losses, control_losses if comparison is None else comparison)
        changed = sum(abs(loss - old) > 1e-9 for loss, old in zip(losses, control_losses))
        print(f"{name:<45} {scale:9.2f} {cost:13.3f} {loss:10.6f}  {rmse:>8}   "
              f"[{lo:+.6f}, {hi:+.6f}]  {changed:7}")
        return losses

    zero_rmse = math.sqrt(statistics.mean(row[2] ** 2 for _, rows in test for row in rows if row[2] is not None))
    report("current rule", lambda *_: 1.0, zero_rmse, tune=False)
    clock_losses = report("clock rule (25%)", lambda trace, _: 1 + 0.25 * gap(trace))
    if use_history:
        print("Learned policy intervals below compare to the 25% clock rule.")
    if args.normalized_grid:
        models = [(8, True, 0, False, False)]
        models += [(width, True, level, True, False) for width in (8, 24) for level in (0, 1)]
        models += [(width, True, 1, True, True) for width in (8, 24)]
    elif args.history_grid:
        models = [
            (0, True, 0), (8, True, 0), (24, True, 0),
            (0, True, 1), (8, True, 1), (24, True, 1),
            (8, True, 2), (24, True, 2), (48, True, 2),
        ]
        models = [(*model, False, False) for model in models]
    else:
        models = [(hidden, use_clock, 0, False, False) for hidden in (0, 8) for use_clock in (False, True)]
    for hidden, use_clock, history_level, normalized, near_stop in models:
        def inputs(row):
            features = row[0] + row[1] if use_clock else row[0].copy()
            if normalized:
                features[10:13] = row[7]
            for group in row[6][:history_level]:
                features.extend(group)
            return features

        training = [
            (inputs(row), row[2])
            for _, rows in train
            for row in rows
            if row[2] is not None and (not near_stop or 0.5 * row[5] <= row[3] <= 1.5 * row[5])
        ]
        held_out = [(inputs(row), row[2]) for _, rows in test for row in rows if row[2] is not None]
        predict, scale = fit(training, hidden, seed=args.fit_seed)
        error = math.sqrt(statistics.mean((scale * predict(x) - target) ** 2 for x, target in held_out))
        center = statistics.mean(target for _, target in training) / scale
        if use_history:
            inputs_count = len(training[0][0])
            group = ("current", "summary", "sequence")[history_level]
            name = f"{group} {inputs_count}in/{hidden}h" if hidden else f"{group} {inputs_count}in linear"
            if normalized:
                name += " normalized"
            if near_stop:
                name += " near stop"
        else:
            name = f"{'tiny net' if hidden else 'linear'} {'+ clock' if use_clock else 'own clock only'}"
        report(name, lambda _, row: 1 + 0.3 * math.tanh(predict(inputs(row)) - center),
               error, comparison=clock_losses if use_history else None)



if __name__ == "__main__":
    main()
