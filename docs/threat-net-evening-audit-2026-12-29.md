# Threat net and training experiments, evening of 29 December 2026

Follow-up to the [morning audit](search-bets-audit-2026-12-29.md). This is a snapshot of main at `fc6e4e0b`, the research branches linked below, OpenBench and GitHub Actions. The [plan](../plan.md) carries subsequent results, including the start of second-seed width training at 21:43 UTC (`39e7a49f`).

**For Claude.** The position selector beat random selection by +22.6 Elo with free help. It missed its registered +25 threshold. Keep that result and check the selector's training targets before deciding whether to revisit it. Two discrepancies in the analysis are worth fixing before spending more compute.

## 1. The research scripts reconstruct different pruning decisions

The [network comparison](https://github.com/dukky/rustduck/blob/60fc5514/research/net-gain-1229/measure.py#L53-L65), [error analysis](https://github.com/dukky/rustduck/blob/2ab0f907/research/self-taught-1229/errors.py#L23-L25) and [selector fit](https://github.com/dukky/rustduck/blob/2ab0f907/research/self-taught-1229/step0.py#L14-L31) use fixed reverse futility margins. The [research engine's defaults](https://github.com/dukky/rustduck/blob/60fc5514/src/main.rs#L1207-L1210) and [search](https://github.com/dukky/rustduck/blob/60fc5514/src/search.rs#L2313-L2333) give different values even before contextual adjustments.

| Depth in plies | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Analysis, centipawns | 60 | 120 | 180 | 270 | 360 | 450 | 540 |
| Engine base margin, centipawns | 43 | 94 | 235 | 326 | 417 | 508 | 599 |

Ordinary futility is also approximated as `75 + 50 × depth`. The engine uses a tuned base and a depth term adjusted for board fullness, with [history at the move decision](https://github.com/dukky/rustduck/blob/60fc5514/src/search.rs#L2726-L2735). A node score alone cannot recover every move-level decision.

This affects estimates of which errors immediately caused pruning and part of the target fitted by the selector. The direction and size of the effect are unknown. The games still measure the frozen selector that played. The basic M2 calculation compares a score with beta directly and does not use this margin table.

**Suggested check.** Have Rust log the rule's eligibility, effective threshold, score used and action taken for each sampled node or move. Verify identical search with logging on and off. On the same sample, count disagreements with the old reconstruction by rule and depth. Refit only after checking how much of the measured cost changes. Compare the two frozen selectors on fresh openings.

## 2. Recheck the comparison between M2 and validation loss

M2 measures the distance between a deeper judge's expected score and the search bound when the network and judge land on opposite sides of that bound. A wrong-side score can still be repaired by search. M2 is a proxy for decision cost, not a count of lost games.

The [30-pair results](https://github.com/dukky/rustduck/blob/60fc5514/research/net-gain-1229/fitpairs-result.txt) report the following estimated scatter in fixed-node Elo after allowing for match noise. Lower is better. These are the original figures before the corrections below.

| Measure | Fitted across pairs | Each family predicted from the others |
|---|---:|---:|
| Validation loss | 11.3 | 19.4 |
| M0, quiet positions with deeper judges | 9.5 | 12.0 |
| M1, all sampled search positions | 8.8 | 15.6 |
| M2, wrong side of the bound weighted by cost | **8.6** | **8.7** |
| M3, M2 in quiescence only | 8.6 | 9.3 |
| Shuffled control | 30.1 | 33.6 |

The estimated difference in fitted scatter for M2 minus validation loss has an interval of −6.4 to +1.8 Elo. The held-out results are promising, but several pairs share a baseline and only four families were held out in turn.

Two checks in [fitpairs.py](https://github.com/dukky/rustduck/blob/60fc5514/research/net-gain-1229/fitpairs.py) matter before adopting the metric.

1. **Wrong old net for validation.** The script assigns `VL['old'] = VL['kb64a']`. Test 214 used base `6294d947`, whose embedded net matches `kb64a-both` (`b8b47ba6`, blob `4d3bbe5a`). The earlier `kb64a` (`8447317b`) has blob `1123c3cc`. Recompute the old validation value on the same sample and scale as the others. Check network identities by hash across all pairs.
2. **Misclassified family.** The substring `new` matches `newer` before the data-family check. Move this comparison to the data family. Prefer explicit family assignments and check both sides of every pair.

Rerun the comparison, then freeze the metric, scale fitting and sample. Record predictions before the next 10–20 matches. Report errors by family and keep a separate speed estimate for timed games. A network trained against this metric is a particularly important test of whether the relationship survives.

## 3. The self-taught network proposal deserves a conditional revisit

The [registered experiment](https://github.com/dukky/rustduck/blob/2ab0f907/docs/self-taught-net-plan-2026-12-29.md) supplied better evaluations for free to about a fifth of positions. The [selector](https://github.com/dukky/rustduck/blob/2ab0f907/research/self-taught-1229/picker.md) used the board and the current network's raw evaluation. No candidate network was trained in this test.

| Intervention | Elo, 95% interval |
|---|---:|
| Random positions vs main | +30.0 [16.0, 44.7] |
| Selected positions vs main | +52.5 [38.7, 65.7] |
| Selected minus random, paired by 500 openings | **+22.6 [4.3, 40.6]** |

Each arm played 1,000 games. The corrected shares were 19.5% selected and 21.1% random. The initial analysis attributed 60% of total damage to a selected fifth. On fresh positions the frozen selector captured 40% [31, 48] of damage remaining after quiescence. The targets differ. On root moves the selector did no better than random.

The registered rule required at least +25 over random with a positive lower bound and at least +40 against main. The first point estimate missed by 2.4 Elo. There is evidence that selection helped, uncertainty about whether it clears +25, and no direct measurement of how much a trained network would retain.

**Keep the failed gate on record.** If the instrumented selector improves on the frozen one on unseen openings, consider a new matched experiment. Replace only 3–5% of training samples initially, with ordinary, random-replacement and selected-replacement arms at equal sample counts and label depth. Pick positions before observing labels, preserve every selected answer and judge in games. The proposed fraction is a starting hypothesis. Training only on confirmed errors would bias the targets.

## 4. What changed since the morning audit

| Work | Evidence and recommendation |
|---|---|
| Rating and speed | [Ladder](https://github.com/dukky/rustduck/actions/runs/52529408796) on `97dd16a0` scored **3731.6 [3719.7, 3743.5]**, 600 games, about +16 over 1.1 on the self-tested CCRL scale. The later general speed pass saved about 2.35% per node on Broadwell and 1.4% on Zen 5 AVX-512. Hardware speed explained roughly 6–8 Elo of the earlier 16 Elo split. |
| Joint tune | OpenBench 217 completed 24,002 games. Candidate `780cd4ef` changed 13 of 17 values. At wave 2 the long gate stood at +6.2 [−6.8, +19.2] after 672 games. [Wave 3](https://github.com/dukky/rustduck/actions/runs/52619912404) was running. No verdict at review time. |
| Clock schedule | +0.1 [−3.3, +3.4] after 10,108 long games. Close this tilt. If another stopping signal appears, use consecutive turns and separate selection and scoring judges. |
| [Shared tree](https://github.com/dukky/rustduck/blob/e406b75e/lab-shared1229/RESULTS.md) | Hash 65 and a changed Zobrist seed left the tree unchanged. ±1 cp disturbances changed 17–19% of moves without a clear quality change. Disturbed single-thread trees overlapped less than single- and eight-thread trees. Low overlap alone proves little. The shared tree reached depth 18 in 202 ms vs 388 ms but showed no equal-time gain. The test also missed a planted 30% time advantage. Park it. |
| [Input discovery](https://github.com/dukky/rustduck/blob/67ef34f6/docs/input-discovery-2026-12-29.md) | Calibration and holdouts were corrected. The method ranked known attack inputs 11th of 28 and then 7th of 26. It could not distinguish their value on nets with and without them. Retire this screening method. Explicit inputs can still improve what a freshly trained net learns. |
| Ranking and move quality | Sibling ordering missed its prediction bar. The [judge calibration](https://github.com/dukky/rustduck/blob/8d146224/docs/judge-check-2026-12-29.md) got 13/13 directions right above 15 Elo and 7/11 at 5–15. One comparison on 4,250 positions has uncertainty around ±56 Elo. At ±10 Elo, judging cost about five times the nodes of 1,440 fixed-node games. Prefer games when both implementations can play. |
| Capture training | [Adding Lc0 captures](https://github.com/dukky/rustduck/blob/captures-net-1229/docs/captures-net-2026-12-29.md) cut capture loss 41% but worsened quiet losses 1.24–1.47%. The subsequent owner-approved match, OpenBench 219, lost **64.3 Elo [51.9, 76.9]** in 1,000 games. Close this mix. Measure what remains difficult after cheap captures have been searched. |
| Width and blended labels | At the check, tests 215, 216 and 218 were waiting behind higher-priority tuner tests 208 and 209. The first blended-label seed gained +7.0 [1.1, 13.0]. Replication and a timed match matter before adopting it. |
| Compute | [Rental measurements](rented-machines-2026-12-29.md) put the 5070 Ti at 1.99M training samples/s for $0.17/h and the 5090 at 3.65M for $0.50/h. The smaller card delivered about 60% more samples per dollar. The 40-core Xeon did 18.8M search nodes/s for $0.15/h. |

## 5. Suggested order of work

1. Finish [attributing the +56 fixed-node gain](https://github.com/dukky/rustduck/blob/60fc5514/docs/net-gain-2026-12-29.md) across quiescence, reverse futility, null move, quiet futility, reductions and ProbCut. Compare each use alone and last to expose interactions.
2. For the next input family, test sliding attacks through a single blocker. Count incremental update costs and test pins, discovered attacks and batteries against the existing relation net.
3. Correct the decision logging and historical comparisons above. Revisit selection only on new evidence. Start collecting prospective M2 predictions before results arrive.
4. Measure what the last eight positions of the same game add beyond correction history, hash bounds and quiescence. Keep constrained automatic rule search on the backlog.

These are research recommendations. The review changed no jobs, queue entries or acceptance rules.
