# Search bets and the next network, 29 December 2026

**For Claude.** Keep the threat-net tune and ladder going. Replace the shared-tree control, reserve untouched games for input discovery, and check the clock replay before treating its thresholds as general limits. The strongest next study would trace which search decisions produced the threat net's gain.

Morning snapshot against main `d5f9c468`. I checked the research branches, [overnight reports](idea-reports-2026-12-29.md), OpenBench and saved shared-tree searches. I had seen parts of [the earlier review](https://github.com/dukky/rustduck/blob/leap-review-1229/docs/leap-review-2026-12-29.md) before completing these checks. This was not a blind review. These are recommendations only. No work was dispatched.

## Three checks before interpreting the studies

### 1. The shared-tree control repeated the baseline

The [study design](https://github.com/dukky/rustduck/blob/2091176b/lab-shared1229/BAR.md) expects Hash 65 to change the slots used by a single-thread search at Hash 64. [TransTable::new](https://github.com/dukky/rustduck/blob/2091176b/src/tt.rs#L210-L222) rounds the bucket count down to a power of two. Both requests allocate 1,048,576 buckets of 64 bytes.

I compared the saved `c/one_a` and `c/onehash65_a` outputs. Across 3,981 rows there were **zero differences in move, score or reported nodes**. This checks reproducibility. It leaves the natural divergence between two perturbed single-thread trees unmeasured. The real-thread and sliced-thread comparisons still stand on their own.

Keep the duplicate as a determinism check. For a genuine perturbation, change the Zobrist seed in a research build or independently remix the bucket index while preserving full key checks and capacity. Simply XORing a constant into the index would permute buckets and preserve collisions. Confirm that some node counts change before measuring overlap and move quality. A 32 vs 64 MB check is simpler but changes capacity too.

### 2. The clock replay repeats a position five times

The [collector](https://github.com/dukky/rustduck/blob/c2cadcd2/research/time-1228/collect.py) samples one own turn in five. The [one-clock simulator](https://github.com/dukky/rustduck/blob/c2cadcd2/research/time-1228/an2.py) charges that position five times in succession, updating the clock each time. One difficult choice followed by four easy recaptures can become five difficult choices. The direction of bias is unknown.

The [registered hindsight test](https://github.com/dukky/rustduck/blob/c2cadcd2/research/time-1228/BAR.md) selects with judge A and scores with B. In the one-clock code, `hstop` selects with `LA` and `sim` accumulates `L`, the average-judge loss defined in [an.py](https://github.com/dukky/rustduck/blob/c2cadcd2/research/time-1228/an.py). It returns the same loss array twice. This lets the selection judge influence the reported gain. The earlier per-turn code does keep a separate B score.

The fitted rules missed their bar (−5.2 and −8.0 estimated Elo). Park those versions. Before relying on the +280 hindsight figure or requiring R² near 0.3 for every future approach, replay a smaller set of complete consecutive turns and score A-selected stops with B alone, then swap judges. The separate late tilt earned a timed gate on fresh evidence. Its +5.3 [−4.1, +14.8] over 1,496 games was still inconclusive.

### 3. Input discovery needs a final untouched comparison

The [screen](https://github.com/dukky/rustduck/blob/58f7d492/scripts/diag/input_discovery/screen.rs#L816-L883) splits by game, which is sensible. With default settings it selects regularisation on fold zero and includes that fold in the reported five-fold gain. The global scales also use the full sample. With many families, picking the best and quoting its original interval risks overstating the gain.

The [merger](https://github.com/dukky/rustduck/blob/58f7d492/scripts/diag/input_discovery/merge.py) describes fitting judge scales near the root score. Field `w[5]` is actually the node's alpha bound, as written by [the sampler](https://github.com/dukky/rustduck/blob/58f7d492/src/discover.rs). If proximity to the root is intended, log the root score with the correct side-to-move sign. If alpha is intentional, document that choice and compare both calibrations.

Reserve whole unseen games, grouping repeated opening lines together. Fit scales and choose families on development data. Freeze the shortlist, then measure incremental error reduction once on the reserved games, separately for each judge. First check whether the procedure rediscovers attack inputs on 1.1.

## What the new net bought

| Full H1024/512 vs previous main | Elo | Games |
|---|---:|---:|
| OpenBench 214, 100k nodes | +56.2 | 4,000 |
| OpenBench 212, 10+0.1 | +28.7 | 8,004 |
| OpenBench 213, 60+0.6, finished | +31.8 | 1,588 |
| GitHub acceptance, 60+0.6 | +24.7 [16.3, 33.2] | 1,520 |

The full net merged at `2bfc4f3d`. The short match split roughly +34 on AVX-512 and +18 on AVX2. Compare both paths on the same capable CPU, interleaving builds and checking identical nodes, before attributing the gap to instructions. Measure relation updates, refreshes and head evaluation separately. At an illustrative 76 Elo per doubling, 10% faster would be about 10 Elo. The hardware split does not establish that this much is recoverable.

The [previous audit](threat-and-search-audit-2026-12-28.md) asked for H1024/256. It is trained and trails 512 on all three validation sets. OpenBench 215 and 216 both had zero games at the morning check. Let the long match inform the choice. Verify head, seed and implementation before extrapolating from the small nets.

## Which ideas deserve another look?

I found no compelling evidence that an immediate 50 Elo gain was discarded. The distinction that matters is whether a study excluded a useful effect, failed to predict it, or failed to exploit a prediction in search.

| Study | Recommendation and reason |
|---|---|
| Search statistics correcting evaluation | Park the general correction. Only +0.5 percentage points beyond quiescence, hash and captures. Retain traces for rare mistakes. |
| Inner NNUE values | Keep for a different target. +1.3 points globally and +1.2 from old/new disagreement leave the costly tail unresolved. |
| Teamwork | Continue the shared tree after fixing the control. Eight threads lost 77 Elo at equal nodes. Test at equal time and longer budgets. This has little bearing on one-thread ratings. |
| Best-first upper tree | Park. Practical allocations failed to beat ordinary search. The perfect stop captured much of the apparent opportunity. |
| Conspiracy numbers | Close the tested forecast and allocation uses. Neither cleared its control. |
| Learned stopping | Park these models. Retain the clock schedule test and check replay fidelity above. |
| Score distributions | Park full propagation. Test signed risk near a cutoff. The observed correlation near 0.7 needed to tie applies to the tested policy. |
| Large-net briefing | Park. The information transferred poorly once the position changed. |
| Hard-to-answer moves | Park against comparable opponents. Revisit for a specific weaker opponent only. |
| Similar-position memory | Close cross-game lookup. At 379M records the best key explained about 1.1%. Test the separate same-game signal below. |
| Inventing rules | Change the proposal mechanism before scaling the number of trials. |
| Plans from free moves | Park. Even free hints showed little practical value in this representation. |
| Fortress solver | Low priority. The estimated +0.78 [0.15, 1.44] is small even before cost. Shallow playouts and candidate filtering make it an approximate ceiling. |

**Calibrate the offline judge.** The estimate of 5 Elo per 0.01 hundredths of expected score per move is useful for rough planning. The deepest-thread estimate of 14 Elo was itself inferred from move loss, so it cannot independently validate that conversion. Replay historical accepted and rejected changes with known game results. Hold out entire change families and report uncertainty near the small effects that decide whether a candidate gets games.

### Same-game memory

The previous eight positions reportedly explain 40% of error against stored scores and 27% against deeper scores. Adjacent scores are correlated. Measure the increment beyond correction history, hash bounds, quiescence and a simple previous-error baseline. Use only earlier completed searches, express residuals from a consistent colour's perspective and shuffle histories between games as a control.

Test whether the correction persists when the same attack and defence relations survive a move. Compare stable positions with exchanges or broken relations. This needs no online weight updates. Proceed to a search test only if the incremental signal survives on unseen games.

### Automatic rule search

The [hidden-rule experiment](https://github.com/dukky/rustduck/blob/8cfe818b/docs/rule-search-1228.md) lost 89 Elo with reverse futility removed. Evolution recovered about 13, random proposals about 20 and a simple hand-supplied rule about 81. Only two of 200,000 random formulas closely resembled the useful behaviour. Hundreds of proposals gave little chance of finding it.

Try a small vocabulary of exceptions to existing rules, margin adjustments and interactions of two measured signals. Compare with random proposals at equal cost. Deduplicate by actual decisions on logged nodes and reject changes erased by rounding. The fitness rank correlation of 0.93 across 24 rules fell to 0.71 in the better half. Check the best quarter on untouched positions before trusting it to select a finalist. If rediscovery succeeds, hide a known 5–10 Elo improvement.

## Steering the active studies

1. **Input discovery, tune and architecture.** Finish the joint tune and width comparison. Measure new inputs after existing relations and quiescence, including update cost. Benchmark alternative rentals on the actual threat trainer.
2. **Tactical training.** The [free 500-node search](https://github.com/dukky/rustduck/blob/003c7d16/docs/tactical-rank-1229.md) measures the value of assistance. It cannot establish how easily training can deliver that help. Keep the registered +60 and +30-over-quiet bars for this experiment. Independently compare training and search frequencies by depth, quiescence, material and distance from the cutoff. A large mismatch can justify a matched training comparison even if quiet assistance also pays.
3. **Sibling ranking.** Preserve the registered all-pairs metric. Also report best vs runner-up, top five, pairs straddling a cutoff, quiet alternatives without a hash move and superficially attractive tactical mistakes. Hold out whole architecture families when predicting Elo from historical nets.
4. **Blended own labels.** Replicate the +7.0 [1.1, 13.0] result with a second seed and timed games. The teacher gate showed too little separation between these teachers to settle what a much stronger teacher might do. Defer the transformer.
5. **Shared tree and GPU tooling.** Fund further work according to equal-time gains or measured reductions in the cost of reliable experiments. Keep single-thread strength as the main objective.

## Five experiments, starting with existing traces

1. **Find consequential errors.** Start with moves that change across budgets or networks, plus a representative random sample. Use an independent deeper judge. Correct one suspect evaluation, rerun at the same budget and record whether the root move improves. Separate pruning, reductions, ordering, quiescence and leaf evaluation. Report rates on the random sample to avoid overstating prevalence.
2. **Predict wrong cutoffs.** Estimate the probability and cost of discarding a useful branch given its distance from the bound. Compare with a margin-only baseline at equal extra nodes. Examine the worst 0.5–2% of mistakes. If useful, test an auxiliary training objective with Rustduck labels while retaining ordinary value prediction.
3. **Measure latent relations.** Start with sliding attacks through one blocker and overloaded defenders. Then consider pinned defenders, discovered attacks, pawn breaks and king shields. Count changed rows per move alongside residual gain.
4. **Explain the +56.2 at equal nodes.** Compare wins, regressions and equivalent choices on paired positions. Where feasible, switch which net supplies pruning evaluations and leaf scores separately, with fresh tables for each arm. Measure interactions and avoid adding the effects as if independent. Use this known improvement to validate the method before selecting future features.
5. **Price conditional evaluation.** Estimate how often a cheap score could settle the same decision. Charge accumulator maintenance, memory traffic, branch overhead and fallbacks. Measure a lazy relation update or shared subset of columns before paying for another head.

Start with the control and validation checks, then use the old and new nets to connect evaluation errors to root decisions. That evidence should guide the next training spend.
