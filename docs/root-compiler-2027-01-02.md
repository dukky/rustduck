# Can one deep network build a small NNUE for this search?

2 January 2027, after the [progress review](codex-progress-2027-01-02.md). The software-only ceiling is measured below.

**My first choice for a leap is to put depth at the root and keep interactions at the leaves.** A slow network sees the starting position once per move. It writes a few thousand weights for a small incremental evaluator shared by the entire search. The evaluator still reads the actual position after each move. Its job is to score the consequences of departures, arrivals and exchanges in the context of this particular game.

The attractive property is that a deeper model can eventually cost the same per leaf. The main risk is that the root knows too little about the tactics ten plies later. **High confidence we can test this cheaply. Low confidence in a generational gain until there are games.** The simpler linear version already looks too weak.

## What changed my mind

- [The evaluation swap](https://github.com/dukky/rustduck/blob/06bdaa25/docs/net-gap-2026-12-31.md) found +111 [98,124] at 100k nodes with the better evaluation free. There is room in the evaluator. That number says nothing about how much a root network can deliver.
- [Real all-pairs weights](https://github.com/dukky/rustduck/blob/3a6c1ed3/docs/net-pairs-2027-01-01.md) bought +12.8 [7.1,18.5] against pf-s2 at equal nodes in OB 253. That comparison includes the training recipe. It gives us a useful working layer to try to reproduce. Even perfect reproduction alone would be a modest win.
- [Teacher experiments](https://github.com/dukky/rustduck/blob/1f1554fd/docs/teacher-net-2027-01-02.md) and the quiet rescue's +8.1 at equal nodes with roughly 4% overhead make me reluctant to pay for more searches inside search. Here the root generates a function that can distinguish descendants. No move scores, replies or additional searches are required at runtime.
- [HyperNetworks](https://arxiv.org/abs/1609.09106) generate weights for another model. [HyperFast](https://arxiv.org/abs/2402.14335) generates a task-specific classifier in one pass from a dataset. Our proposed input is just a board. Whether it is informative enough is the question. The earlier [dynamic layers](dynamic-layers-2027-01-01.md) recompute context at each node. They are the strongest competing design to price against.

## Small experiment with the existing trained net

I recorded 531,039 evaluation-cache misses from 40 searches of 25k nodes, with a fresh 16 MiB hash each time. First 40 roots of the reply diagnostic in file order. No judge scores used. Main's search generated the boards. Offline I evaluated both orientations of the 64 signed all-pairs channels before clipping, excluding pawn-pawn pairs and using the trained blocker classes.

The first 12 roots fit a simple generic piece-square table. On the other 28 I tested only the chronological second half, 185,484 board visits. Nearby means adjacent misses with two or three piece-square feature changes in that view, 75,217 pairs per view on average. They need not be legal consecutive moves or siblings. Visits can repeat. An eight-channel pilot and the extensions below used the same roots.

**Percent of squared error removed** relative to copying the root layer everywhere, or predicting zero change between nearby visits. Pooled by error, with 95% percentile intervals resampling 28 whole searches 5,000 times. This measures raw activation fidelity. A few channels could dominate and useful information may disappear after clipping or already exist in the ordinary accumulator.

| Approximation | Board | Nearby change |
|---|---:|---:|
| Generic piece rows, bias adjusted to match this root | −21 [−42,−7] | −22 [−43,−7] |
| Root-specific piece rows | 55 [47,61] | 29 [16,38] |
| Also fit on first 64 exact layer observations | 62 [56,66] | 32 [20,41] |
| First 256 | 70 [65,73] | 39 [28,46] |
| First 1,024 | 77 [74,80] | 48 [39,54] |
| Generic plus first 1,024 | 75 [71,77] | 38 [29,45] |
| Root plus 1,024, also fit nearby changes | 74 [70,76] | 43 [34,49] |
| Full pair interactions with root blockers frozen | **93 [92,94]** | **86 [85,87]** |

The generic fit is a weak sequential control. The early observations require expensive answers and six fitting passes. Treat them as diagnostics only. The last row still does quadratic work. It isolates where the information lives and sets a reference for compression. None of the percentages is a fraction of Elo retained.

For root R, define W(i,j) with blockers fixed at R and zero diagonal. Set row i to the sum of W(i,j) over j in R. Sum the rows of the current board and subtract the root's pair sum once. This is exact at R. For each feature changed relative to R set d to +1 for an arrival and −1 for a departure. The missing term is exactly

    sum over i < j of d[i] * d[j] * W(i,j).

On average there were 8.03 departures and 5.48 arrivals per view, including captures and occasional orientation changes. Removing arrival-arrival terms alone cuts nearby fidelity from 86% to 68%, dropping departure-departure gives 76%, dropping the cross terms gives 39%. A first-order blocker correction also hurt (29% to 26% on the simple table). **Prioritise interactions between what left and what arrived.** The result does not justify ignoring blockers in chess. Our existing attack features still observe the board.

[Code and raw error sums](../scripts/diag/root_compile/). Run `python3 scripts/diag/root_compile/report.py` to reproduce the table. To regenerate on a test CPU use `bash scripts/diag/root_compile/run.sh TACTICAL_RANK_DIR AP_FILE` with the tactical-rank-1229 archive and ap32h-s2 net.bin.ap (SHA256 608de40647d219cef7dd48a9bace922bbcd95a5307230109343fc74651a70c85). Source snapshot 902093d9. The runner packages the scratch build steps. Rows store root, perspective, piece count, visit and nearby counts, five change totals, then board and nearby squared error sums in report order with the reference first.

## The design I would test

1. **Generate a small residual.** Encode the root pieces and their relations with a few rounds of attention. Generate two signed coefficients per piece-square per lane, initially 16 lanes per view. A cheap candidate is a learned 768 × 8 basis multiplied by a root-generated 8 × 32 matrix per view. That costs 393,216 multiply-adds for both tables plus the encoder. Tables occupy 48 KiB at int8. A shared basis restricts what can move with context. Compare to a richer per-square decoder in the free test.
2. **Use the existing pairwise multiplication.** Maintain two sums over the signed edits, with learned offsets so a single edit can matter. Their product contains the missing cross terms. Use multiple products with signed output weights. The first prototype should replace 16 existing products, preserving the rest of the head. Train through actual clipping and integer rounding. Keep root coordinates fixed for this block across king moves, map back to the current head convention, and test captures, promotions, castling, make/undo and transpositions against full refresh. Keep ordinary king buckets untouched. Separate tables and accumulation still cost time.
3. **Train by search, split by game.** Sample groups of actual descendant boards including cut nodes, failed moves and quiescence. Generate weights once per group. First learn the expensive component offline. Then train end to end on allowed data using the same chess targets for every arm. Include transpositions reached from different roots, penalise inconsistent scores, stratify by edit count, and check calibration through exchanges and king moves. No held-out validation positions in training.
4. **Keep the evaluator stable.** Freeze one version across all iterations and workers. A new root invalidates prior numeric TT entries and cached evaluations. Preserve legal move hints, isolate correction histories and check reset costs. Compare against both a reset ordinary net and normal warm main in consecutive game positions. If context churn eats the gain, test freezing it across several real moves with a predeclared refresh rule. Never change it halfway through an iteration.

### Stop cheaply

- **First, a software-only ceiling.** On fresh game-disjoint searches, substitute the frozen-blocker sum into the actual ap32h-s2 head. Measure score changes against the exact head on legal siblings and real search decisions. Include an ablated layer and an ordinary head refitted without the layer. If the ablation barely matters here, abandon this surrogate. Then fit small per-root products offline with privileged early samples. Aim to recover at least 70% of the ablation's sibling score-difference squared error on later unseen boards. This is a proposed screen, no mathematical upper bound.
- **Test the reason for conditioning.** Compare the root-only generator with identical static products, shuffled roots matched on phase, ordinary extra lanes and the lean dynamic layer. Hold data, training budget and inference width fixed. Stop if correct roots do not reliably win across two seeds on fresh games. A static winner belongs in the existing factored-pairs study. Test a larger encoder before scaling up training. If no additional gain, drop the leap claim.
- **Price everything.** At [571 ns per node](reply-cost-2027-01-01.md), 1% of 25k, 100k and 1M nodes allows 143 μs, 571 μs and 5.71 ms respectively for setup. These are budgets, unmeasured here. Time setup separately, then include table traffic, altered cache reuse and real time management. Compare at fixed nodes and equal clocks. At 76 Elo per doubling a 5% time increase costs roughly 5.3 Elo. I would reserve the leap programme for evidence of a path past +50 timed with increasing encoder size. Small wins can go through normal testing.

### Software-only ceiling result

The frozen blockers kept **80.1% [76.7%, 83.4%]** of the sibling score information lost by removing the layer. The two compact fits missed the proposed 70% recovery screen and had higher error than ablation. The pair information survives at the score level, but this fitting recipe did not compress it into a small evaluator.

The replay took the joined `ap32h-s2` checkpoint used in OB 253 (`380fdfa5…`) and used its original engine source `5eb6d942`. Each root ran exact pairs, frozen blockers and ablation independently at 25,000 nodes, one thread and 16 MiB hash, clearing tables between runs. The frozen arm uses the root occupancy only for the between-square count. The current position still supplies the two pieces and the king orientation. Scores use the actual quantized head and the engine's static evaluation scale. Exact and frozen scores agreed at every root by construction and were checked in the runner.

The 64 roots came from distinct opening setups in the tactical diagnostic archive, excluding the first 40 openings from the activation study. These are fresh replay searches of archived games. Twenty-four roots fit the ordinary head's final readout on the ablated activations, with a residual fitted to the exact scores. On the other 40 roots the first 128 cache misses supplied privileged labels for the products. Later cache misses supplied the parents of legal siblings. A child that matched an early or refit board was left out of the sibling comparison.

The two compact fits used 32 signed products of additive piece-square edits, with offsets on both factors. The first fit per-root output weights over fixed projections. The second also updated the per-square factors on that root's early labels. Both predicted a residual on the ablated score. This is a small offline fit of the proposed form. The trained root encoder and quantized specialist remain unmeasured.

| Arm | Sibling difference RMSE (engine score units) | Ablation error recovered | Picked an exact-head top move |
|---|---:|---:|---:|
| Ablated layer | 42.08 | 0% | 388 / 460 |
| Frozen blockers | 18.75 | 80.1% [76.7%, 83.4%] | 429 / 460 |
| Ordinary head, final readout refitted | 39.72 | 10.9% [8.9%, 13.0%] | 390 / 460 |
| 32 products, readout fitted | 55.56 | −74.3% [−98.1%, −56.0%] | 364 / 460 |
| 32 products, factors and readout fitted | 49.83 | −40.2% [−56.0%, −28.6%] | 365 / 460 |

Sibling errors pool 240,998 differences over 14,483 children from 460 parents. Intervals resample whole roots. In the live searches frozen and ablated each picked a different move from exact in 14 of 40 roots. They differed from each other in 12. The exact evaluator is a fidelity reference. Move changes in this run have no independent strength judgment.

Run `bash scripts/diag/root_compile/ceiling_run.sh AP32H_JOINED_BIN TACTICAL_RANK_DIR/judge.txt`. The runner checks the checkpoint identity and stores the root list, build log, search output and raw replay in a scratch directory. The first step supports the frozen-pair reference and gives no pass for the tested product fit. A compact fit tied directly to the frozen pair table would be a different approximation to screen before training a generator.

## The more dependable 10–20 Elo target

**Back a sequence of independently gated improvements.** No single result supports a nearly certain +10–20 at equal clocks.

1. **Highest confidence engineering change — share rare attack rows during training and fold them before export.** Already underway. The 256-wide run improved loss 0.61% [0.37,0.83] at 400M with one seed. Verify quantised equivalence and clipping by row frequency. Test conditional on wide pawn pairs, then at production width. No added inference work is the reliable part. The wide pawn run's existing forecast is +3.5 [−1,+8].
2. **Best route to the rest — one joint tune on the winning calibrated net.** The last one earned +8.9 [3.7,14.0] at 60+0.6 in OB 229. Compare calibrated new net with old search, old net with new tune, and both together against current main on the same held-out openings. Check that each tuned knob actually changes rounded decisions. A repeat of the last tune plus the pawn forecast would be about +12. That is a scenario, with no guarantee of additivity or repeatability. Judge the package directly on the clock.
3. **One new cheap training test — supervise both halves of the existing last layer.** Two independent nets averaged for free gained about +15 twice at 25k nodes in the [teacher summary](https://github.com/dukky/rustduck/blob/1f1554fd/docs/teacher-net-2027-01-02.md). [TabM](https://arxiv.org/abs/2410.24210) suggests testing shared computation. Split the 32 final hidden units into two groups. Each training prediction gets the common bias and skip plus twice its group's contribution. Their logit mean is algebraically today's [exported head](../src/nnue_head.rs). Keep its loss primary and add weak individual losses during a matched continuation. Compare with ordinary continuation and a generic regularisation control. Check whether the skip absorbs everything, and score only exported weights. With squared logit loss this just penalises disagreement. It may suppress useful specialisation. This is a cheap regularisation experiment, with no basis for claiming the independent nets' +15.

No new jobs scheduled. Follow the existing training-data rules, owner priorities and GitHub acceptance gate.
