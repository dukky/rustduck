# Bounded evaluation audit and a proposed test of disagreement inside search

1 January. Snapshot d319c740. Research backlog after the current work.

## Was eight minutes enough?

Yes for counting the opportunities. Parking the current implementation is reasonable. The original free-certificate stop rule was **not met**. Keep one variation on file. [Original proposal](bounded-nnue-2027-01-01.md) and [Claude's report](https://github.com/dukky/rustduck/blob/c8b89c7e/docs/bounded-nnue-price-2027-01-01.md).

I checked the search hooks, shadow accumulator, cost calculation and raw totals. The two budgets cover 1.8M and 15M nodes on the same 60 roots. The full-work shadow at 250k matches 7,923,705 updates and differs by 17 rows out of 104,783,803. The hooks charge deferred updates, including revisits, and the two original rules share a shadow. These are counts on the original search tree. Timing, learning the cheap score, and the cost of returning a conservative bound in play remain open.

Recomputing from [the 250k totals](https://github.com/dukky/rustduck/blob/c8b89c7e/research/bounded/n250000.tsv), weighting row and update savings by 25.6 and 13.0 and charging a two-point head, gives the following estimates.

| Rules | Radius | Attack work avoided | Time saved today | Time saved vs a net costing 35% extra |
|---|---:|---:|---:|---:|
| Stand pat and reverse futility | 0 | 40.2% | 13.0% | 20.0% |
| Same | 25 | 34.0% | 10.7% | 16.7% |
| Same | 50 | 29.1% | 8.8% | 14.1% |
| Also settle the late quiet's child comparison | 50 | 42.5% | 13.9% | 21.3% |
| All three | 100 | 32.0% | 9.9% | 15.6% |

- The original proposal parked the leap if a free certificate saved under 10% across both rules. The idealised zero-radius case clears that bar even after overhead. Claude added a more demanding fixed radius of 50 and priced a head. That was a defensible prioritisation decision. My original 1.20× example for those two rules was too optimistic.
- The hook tests full score minus R for the first two decisions. A deployed lower endpoint equals cheap score minus predicted R. For a bounded correction it can be anywhere from full score minus 2R to the full score. The fixed-R row is a scenario, not a mathematical ceiling for a learned interval. Likewise the 42% loss is the fraction of the validation improvement over a proxy with **mean attack sums** destroyed by a fixed clamp. It cannot be transferred to a jointly trained head or to Elo.
- The third comparison is especially appealing because the caller only needs a Boolean. But at R=50 the shadow records 3,831,048 repeat requests without a known full value against 7,570,563 baseline evaluations, up from 825,097 with two rules. At two points per baseline pass, repeats alone could add another percentage point unless cached. The richer net still costs **106.3% of main** after the apparent 21.3% saving. That assumes all new work is equally avoidable.
- **Reopening condition.** When a real expensive feature wins at fixed nodes, put only that feature behind a learned interval. Record both endpoints and the actual sign of the correction on fresh searches. Price all three rules, partial cache hits and reconstruction. Compare against today's engine and the always-full new engine. Use an equal-return control for fail-soft effects. Keep the existing attack net out of the first rebuild.

## Next bet for the backlog — use two evaluations to decide which cuts need verification

The concept is to pack two separately trained views inside one incremental evaluation. Use the mean for ordinary scoring. Where their disagreement predicts a costly false cutoff, spend a small local verification budget. The potential beyond a better average comes from changing where search spends time.

Rustduck already played two full evaluators for free. EMBED plus rel512c gave +14.9 [6.0,23.9] at 25k, and a mix with the older pieces-only evaluator gave +15.3 [6.6,24.0]. The first missed the registered leap bar. Treat the average as a control. The proposal needs to beat it. Paid root voting also failed. Here both views are computed inside the normal evaluator and can act before a branch disappears. [Prior experiment](https://github.com/dukky/rustduck/tree/11653a50/research/net-mean-1231) and [root voting](bets-audit-2027-01-01.md).

### What the archive adds

[Replay script](../scripts/diag/ensemble_replay.py), run with `python3 scripts/diag/ensemble_replay.py ~/rustduck-data`. Uses archived Rustduck scores only for predictions. The outside labels are evaluation only. Net numbers index the script's members list from zero. No training on validation positions.

I reproduced the [original block sampling](https://github.com/dukky/rustduck/blob/tactical-rank-1229/tools/rank/valfen.py) of 200k val-g19 records. Choose each scalar on every tenth position in the first half, evaluate on the second half. These legacy data are diagnostic. Current validation and fresh games decide any new model.

| Archived scores | Calibrated loss | Mean lost expected points per 100 choices, own judge | Outside subset |
|---|---:|---:|---:|
| EMBED | .018350 | 4.11 | 6.33 |
| rel512c | .018542 | 4.33 | 5.58 |
| Equal mean | .018020 | 3.97 | 5.55 |
| Mean of EMBED and kb64a-full | .018022 | 4.05 | 5.45 |
| Mean of six | .018025 | 3.94 | 5.39 |

Averaging the two separately completed quiescence scores differs from averaging static values inside quiescence. The former is all this archive permits. The small choice differences are uncertain. Adding four more models barely moves loss.

**The new diagnostic.** For each root select the highest average Q move. Keep nonzero mean scores within 150 search units of equality. Flag a disagreement of at least 75 between the two Q scores. A serious error means the longer judge scores the chosen move at least .05 across equality in the opposite direction. For comparison, match low-disagreement cases by sign and 25-unit bands of absolute mean Q. Expected counts reweight their error rates to the flagged group.

| Partner of EMBED | Flagged | Serious errors | Expected from matched cases |
|---|---:|---:|---:|
| rel512c | 190 | 26 | 11.1 |
| kb64a-full | 229 | 29 | 11.9 |
| rel512c, outside subset | 30 | 4 | 1.2 |
| kb64a-full, outside subset | 26 | 4 | 0.9 |

For rel512c, even the unflagged group contains 122 serious errors. The flag catches only 26/148. Thresholds and bands are exploratory, the samples overlap, and four outside errors are sparse. These are selected root moves with equality as a surrogate window. Real internal thresholds, static scores, game phase, existing correction history and cost could remove the signal entirely.

### First falsification, before any new net

1. Run both existing frozen evaluators in an isolated recorder on fresh Rustduck games. Start with null-window reverse-futility cuts. Hold the move history and TT context fixed. Compare each net to the *actual* cutoff. Verify a stratified sample of cuts and continuations with independent deeper Rustduck searches. Record false cuts that change an ancestor's decision and the extra cost of verification. Test disagreement after controlling for margin, depth, material, volatility, history and TT. Match controls on **extra nodes**. Test both directions of disagreement.
2. At equal counted nodes give both scores free to every arm. Compare single, mean, mean plus verification chosen by margin alone, and mean plus verification chosen by disagreement. Include shuffled disagreement within bands and an oracle to price the whole opportunity. Verify by suppressing that one cutoff and letting normal search continue. Charge every resulting node. Start at 25k, confirm at 100k on fresh openings. My proposed leap screen is +20 over the better of mean and margin with lower end positive, plus +35 over single. Park the leap if even the oracle cannot reach this range. No benefit from disagreement means the prior mean verdict stands.
3. Only after a pass, pack two independent 512-wide models into 1,024 columns with shared feature indexing, independent lane weights, 256 attack columns each and two separate small heads. Preserve each perspective's pairwise products within each model. One row lookup can serve both if maps match. Measure the width loss, extra head cost, disagreement retention and cache footprint. Cache the mean and recompute or store disagreement only where justified. Test equal-clock games, current validation and CI. [Packed ensembles](https://arxiv.org/abs/2210.09184) and [BatchEnsemble](https://arxiv.org/abs/2002.06715) motivate the cost-sharing experiment in other domains.

High confidence applies to the cost arithmetic and the observed archive association. The leap depends on two open questions, whether disagreement can beat existing search signals on expensive decisions and whether the two narrower models keep enough independent strength. This is a proposed ceiling test after the current queue.
