# Teach the shallow search what the deeper search discovered

1 January 2027. Proposed experiment. No engine change or training. My next choice for a cheap falsification test.

## The bet

When extra thinking finds a substantially better move, train the existing NNUE on the **two short lines that made the earlier search prefer the wrong move**. The aim is to discover the improvement earlier on fresh positions, with the same evaluator cost. The useful finding here is how to choose lessons. Whether the lesson can be learned is open.

For example, a shallow search prefers A at +10. It dismisses B at −20. A deeper search discovers B at +90. Updating the root towards +90 gives both moves the same parent. Instead replay A and B at the short horizon, find the evaluations responsible for their scores, and train their difference in the direction of B. The deeper search supplies a preference. It does **not** prove that the short line ended in a winning position. It might have found a different reply entirely. That distinction motivates the first experiment below.

## Evidence before training

I replayed the [second-opinion archive](https://github.com/dukky/rustduck/blob/46d8ce8e/docs/bet-second-opinion-2026-12-31.md). Use the last completed iteration by each node budget in one 500k run. Keep later scores within ±450 engine search units. A discovery means a different move leads and the root score from the same player's perspective rises by at least 50. An improvement or regression means a difference of at least 0.05 in the mean expected score of the archive's two outside judges at 1M nodes after each move. These scores are for auditing only.

| 25k to 100k, 5,535 eligible roots | Cases | Improved | Regressed | Mean change in expected points out of 100, 95% interval |
|---|---:|---:|---:|---:|
| All switches | 1,450 | 327 | 117 | +2.43 [2.03, 2.89] |
| Score fell by at least 50 | 99 | 19 | 11 | +1.36 [−0.39, 3.02] |
| Score rose by at least 50 | 126 | 69 | 7 | +8.16 [5.44, 10.78] |
| Rise, both moves quiet and non-checking, outside check | 95 | 50 | 7 | +7.06 [4.10, 9.93] |
| Rise, new move still leads at final iteration | 98 | 62 | 1 | +10.64 [7.56, 14.00] |

Rows overlap. The last row has 35 smaller differences. Requiring both judges individually to clear five points gives 54 improvements and one regression. Retention is additional training-time information and costs extra. The unrestricted rise group covered 8.7% of switches and about 29% of the switches' aggregate signed gain. It occurs on 2.3% of eligible roots. Even perfect capture of these examples alone would leave most gains elsewhere. No conversion to Elo is justified.

- **Later horizon.** From 100k to 500k there were 77 rises among 1,261 switches, 37 improvements and three regressions, +7.85 [5.58, 10.23]. Same roots, overlapping search, no independent replication.
- **Source split.** At 25k to 100k the mean was +8.49 on match positions and +7.82 on held-out T80, 63 rises each. Keep both sets strictly outside training.
- **Cost control.** An extra 30k search excluding the new winner, requiring a 50-unit lead over that search, found 73 improvements and nine regressions in 152 switches. The rise alone uses information present in the original iterations. The expensive check adds little precision here.
- **Short budget warning.** At 5k to 25k, only 107 of 185 rises had both moves judged. Of these 45 improved and 16 regressed. Coverage depends on other searches selecting the moves. Do not assume cheap datagen has the same precision.
- **Rejected starting idea.** I first considered penalizing alternatives whose child quiescence exceeded the stored parent score. In the tactical archive with the maximum longer child score as a parent proxy, EMBED's first Q choice lost at least five points by the outside judge in 10/45 overshoots above 100 versus 63/223 non-overshoots. No obvious enrichment. A finite search score is an unreliable hard ceiling.

All thresholds and subgroups are exploratory. Intervals resample games within each row, conditional on selection. The trace follows one long run, so checkpoint results can differ from separate short searches. Reproduce with [search_discoveries.py](../scripts/diag/search_discoveries.py) and both local archives. Output after the group name gives cases, judged cases, gains, losses, mean and interval in points, then the strict two-judge counts and final move retention.

```sh
scratch=$(mktemp -d)
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > "$scratch/chesslib.py"
PYTHONPATH="$scratch" python3 scripts/diag/search_discoveries.py "$HOME/rustduck-data"
```

## Test whether the short lines are the right place to teach

1. **Before buying labels**, log the two checkpoint leaders and scores during fresh Rustduck self-play. Freeze the 50-unit rise rule, compare all switches, falling scores, the [R+ filter](https://github.com/dukky/rustduck/blob/bet-challenger-1231/docs/bet-challenger-2026-12-31.md) and random roots. Use matched generation and verification nodes. A dedicated 100k sweep at the archive rate would cost about 4.4 million nodes per rise before verification. Prefer existing long self-play. Recheck a sample of both moves independently with Rustduck, equal budgets, fresh tables and original history. Record how often the earlier preference survives a clean short replay.
2. **First decisive test, no fitting.** At both root moves replay a short full-window search to the same depth with isolated state. Track the leaf that supplies each exact backed-up value, including quiescence stand pat and sign. Exclude terminal, draw, clipped, TT-only, fail-bound and pruning returns with no attributable evaluation. Record coverage on all selected roots. Give the two leaves opposite, bounded shifts favouring the later winner. Rerun normal short search from scratch, limiting the shifts to those board keys. Compare the gain against equal shifts at random leaves matched by ply and side and an intervention favouring the winner directly at the root as a positive control. Count failed replays and unreachable leaves as zero. Report both selected and all-switch denominators. If the upper 95% bound on the effect above random is below 20% of the root intervention's gain, park this particular mechanism. This proposed bar is a research decision.
3. **If reachable**, use an ordinary absolute-value training mix plus a capped pairwise loss on the two shallow leaves oriented to the root player. Require the later move to lead by a small margin only on verified pairs. Freeze the paths for a short training block, then regenerate with the new student. Preserve ordinary anchors and monitor leaf drift. Never give both leaf positions the root's score. Compare ordinary training, extra deep root labels, the same pairs with absolute leaf labels, and random-switch pair training at matched cost. Keep whole game and opening families separate. Check early that the pipeline can learn an injected error. The older challenger study failed this control.
4. **Success means transfer.** On untouched games measure total regret across all positions including new damage, then equal-node and timed games against the current champion. Require a second seed, longer clock and the usual CI gate. Stop if only the mined examples improve. No new runtime head. No training on other engines, the archived judges, or held-out positions.

## Why try this despite earlier failures?

[TDLeaf](https://arxiv.org/abs/cs/9901001) connects search decisions to evaluated leaves. [Bootstrapping from Game Tree Search](https://proceedings.neurips.cc/paper/2009/hash/389bc7bb1e1c2a5e7e147703232a88f6-Abstract.html) learns from search results. [Comparison training](https://www.ofai.at/papers/oefai-tr-2000-31.pdf) provides a precedent for preferences. The proposed contribution is the signed discovery filter, paired earlier paths and a causal test of whether those paths can change play.

Rustduck's temporal-label trial blended later game scores. The sibling study measured old nets' rankings. The late-switch study found substantial search instability. The challenger study found that many cheap mistakes disappear at normal depth. These are reasons to demand independent verification, later-horizon examples and the intervention test. None establishes that the earlier evaluation caused the miss. The strongest alternative explanation is that deeper search found a continuation absent from both short lines.
