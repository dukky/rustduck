# An NNUE that can prove when it can stop evaluating

The bet is to let Rustduck buy a larger evaluator by making the cost depend on the search window. Train a cheap NNUE to produce a score and a radius. Train the expensive attack features to produce a correction that stays inside that radius by construction.

```
base, radius = cheap_head(piece_features)
full_score   = base + clamp(attack_head(piece_features, attack_features), -radius, +radius)
```

The full score lies in the interval even if the cheap network makes a bad prediction. This is a guarantee about this particular evaluator. The ordinary search can still make errors. Bound the correction in the actual integer evaluation domain, carry endpoints through Rustduck's scaling, correction history and hash-bound refinement, and preserve the stalemate check.

If even the lower end of the interval beats beta, quiescence can stand pat without materializing the attack features. Reverse futility can follow using the largest margin possible across the interval, including either value of improving. At other nodes the engine can request the full correction. Initially use only stand pat, on raw-eval misses outside check. Keep the accumulator lazy and account for the cost of later reconstruction. The lower endpoint is a fail-soft score change even when the cutoff is guaranteed, so play can change. Use an always-full control with the same bounded return on eligible exits to verify parity and measure the speed mechanism. Compare that control separately with ordinary full-score fail-soft play. Never put a partial evaluation in the raw-score cache.

## What raises and lowers the odds

Rustduck's previous lazy gates paid to guess the omitted score. At 0.1% wrong skips, stale attack sums and a cheap predictor together skipped 11.6% of tested evaluations. The predictor trial's own overhead was about 2%. One aggressive retry saved about 5.5% of time and carried a strength risk. An architecture that bounds its correction changes the trade-off. It pays for a small radius when that is feasible and pays for the full score when the window requires it. The older figures are evidence against simply repeating lazy evaluation. [Cheap evaluator study](https://github.com/dukky/rustduck/blob/cheap-trainer-1230/docs/cheap-net-2026-12-30.md)

Attack inputs take about 37% of AVX2 time per node in the latest study. If certification avoids half of that cost and adds two percentage points of overhead, the ideal factor is **1.20× nodes per second**. On a CPU where attack processing is 30%, the same assumptions give 1.15×. These are sensitivity calculations. A fraction of evaluations is different from a fraction of cost, especially when a later child needs the postponed accumulator. The bigger prize would be to put through-blocker or full-width relation features in the deferred evaluator. Use the observed price of the current net as the first target. [Attack cost study](attack-inputs-cheaper-2027-01-01.md)

The plausible failure is that the interval has to be wide exactly where we need it tight. Trustworthiness is structural, but usefulness is learned. Selective computation in [early-exit neural networks](https://proceedings.mlr.press/v244/jazbec24a.html) is the inspiration. Here the search supplies the threshold and clipping gives a deterministic interval for an integer score.

## First experiment

1. **Price the ceiling on a server.** Sample raw-eval misses along representative searches with actual windows. Measure how much attack work is avoidable if a free certificate can settle every eligible stand pat and reverse-futility exit. Repeat with deferred updates really omitted on the same tree, using precomputed full scores in isolated replays and charging any catch-up updates. Count overlapping savings once. If the upper ceiling across both rules is below 10% of total time, park the leap claim. Also collect net-score pairs and margins for the next step.
2. **Fit a small screen on own training data.** Match the cheap and full heads to their corresponding score targets and sweep the radius penalty. Include an unbounded additive net at the same size and a fixed-radius control. Track quantized full-score quality and the attainable certified savings on disjoint games. Pay for the cheap head on all paths. A wide-radius model is the high-quality end of the curve. Showing a useful frontier matters more than one chosen radius.
3. **Split strength from speed.** At equal nodes, compare the always-full model against main, then compare ordinary fail-soft scores with the consistent bounded return. For timed play compare both with the version that actually skips work. Use the usual CI gate. Only increase deferred capacity after demonstrating a better strength per millisecond curve on the current footprint.

No new inference machinery beyond a second small output and a conditional evaluation is needed for the first screen. The experiment can fail before a full training run. The possible gain is larger than a narrower net because the expensive features can become richer while their average cost falls. Both halves of that claim require measurement.
