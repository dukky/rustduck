"""Pre-specified replication: ensemble of 10 eight-unit nets (own clock inputs), both split directions."""
import math, random, statistics, sys
from pathlib import Path
from fit_clock import load_turns, fit, gap
from fit_vs_rule import interval, run, matched

clover = load_turns(Path(sys.argv[1]), "loss")[0]
ladder = load_turns(Path(sys.argv[2]), "loss")[0]
opens = sorted({t["opening"] for t, _ in clover}); random.Random(11).shuffle(opens)
halves = [set(opens[: len(opens) // 2]), set(opens[len(opens) // 2:])]
for direction in (0, 1):
    held = halves[direction]
    test = [x for x in clover if x[0]["opening"] in held]
    train = [x for x in clover if x[0]["opening"] not in held] + [x for x in ladder if x[0]["opening"] not in held]
    for use_clock in (False, True):
        inputs = (lambda r: r[0] + r[1]) if use_clock else (lambda r: r[0])
        ex = [(inputs(r), r[2]) for _, rows in train for r in rows if r[2] is not None]
        models = []
        for seed in range(10):
            predict, sc = fit(ex, 8, seed=100 + seed)
            center = statistics.mean(t for _, t in ex) / sc
            models.append((predict, center))
        cache = {id(r): statistics.mean(1 + 0.3 * math.tanh(p(inputs(r)) - c) for p, c in models) for _, rows in test for r in rows}
        one = lambda *_: 1.0
        target = statistics.mean(run(test, one, 1.0)[0])
        rule = lambda trace, _: 1 + 0.25 * gap(trace)
        _, (rc, rl) = matched(test, rule, target)
        f = lambda trace, row: cache[id(row)] * (1 + 0.25 * gap(trace))
        _, (c, l) = matched(test, f, target)
        lo, hi = interval(test, l, rl)
        ch = sum(abs(x - y) > 1e-9 for x, y in zip(l, rl))
        print(f"split {direction} clock={use_clock}: test {len(test)} / {len(held)} openings, rule loss {statistics.mean(rl):.6f}, "
              f"ensemble {statistics.mean(l):.6f} ({100*(statistics.mean(l)/statistics.mean(rl)-1):+.1f}%), spend {statistics.mean(c):.3f} vs {statistics.mean(rc):.3f}, "
              f"delta 95% [{lo:+.6f}, {hi:+.6f}], changed {ch}")
