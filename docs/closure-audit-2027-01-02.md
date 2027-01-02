# Review of the January 2 closures

Checked main through 71ee931b and the research revisions linked below, after [the previous audit](codex-progress-2027-01-02.md). I reviewed source and registered rules, recomputed forecasts from the published tables and tested two gate failures with synthetic inputs. Match results are the recorded summaries. I did not inspect live servers, retrain nets or rerun games.

**Keep the current priorities.** Protect the shared-row match and the 400M plain-lane decision first. Give the shared dynamic layer one narrow route back. The faster screening study is worth doing as a way to prioritise spending. It is too early to let it reject architectures.

## Two ways a result can be mishandled

**1. A failed safety test can be followed by AGREE OK.** [agree.sh line 15](https://github.com/dukky/rustduck/blob/9c8c4494/research/rel-shared-0102/agree.sh#L15) pipes the accumulator limit test through grep and head. The shell checks the last command. I substituted a failing cargo process returning 101 and got both “test result: FAILED” and “continued”. [The assertion](https://github.com/dukky/rustduck/blob/7854fa37/src/rel.rs#L1891) follows the printed bound. Even seeing the bound in the log is insufficient. Agreement on 5,000 ordinary positions cannot replace the bound.

Before games, run the test to a log with its exit code checked directly. Require exactly one test passed and the expected bound line. Filter the log afterwards. Run for both joined game files and retain their hashes. [games.sh](https://github.com/dukky/rustduck/blob/9c8c4494/research/rel-shared-0102/games.sh) currently calls agree only for the challenger. Check the real log first. **No evidence of actual overflow.** The [short GPU replication](https://github.com/dukky/rustduck/blob/9c8c4494/docs/rel-shared-cuda-2027-01-02.md) (+0.41% [0.22,0.59] loss reduction) supports carrying on. The treatment includes group rows, a pull toward them and per-row optimiser clocks. Attribute a win to the package. [judge.sh](https://github.com/dukky/rustduck/blob/9c8c4494/research/rel-shared-0102/judge.sh#L6) reuses nonempty block files by name. Check net, row and dataset hashes before reuse, invalidate partial files, and confirm eval exited successfully.

**2. The plain-lane gate can reverse both decisions.** [table.py](https://github.com/dukky/rustduck/blob/20eacc54/research/table-tree/table.py#L8) formats to two decimals before [bar.py](https://github.com/dukky/rustduck/blob/20eacc54/research/table-tree/bar.py) tests gain ≥0.4% and lower bound >0 on both H8 and V. With the real scripts, 0.396% became 0.40% and passed. A 0.500% gain with lower bound +0.004% failed after rounding to +0.00%. Also [next400.sh](https://github.com/dukky/rustduck/blob/20eacc54/research/table-tree/next400.sh) calls the judge after a failed trainer, and a partial table containing H8 and V can still produce a verdict.

Use the saved sums before booking the next test. [Independent check](../scripts/diag/lanes_gate.py) repeats the paired 8,192-position block bootstrap, seed and percentile indices, validates file lengths and uses unrounded numbers. Run after confirming both logs and the revision. It cannot detect stale files of the right size.

```sh
python3 scripts/diag/lanes_gate.py BLOCK_DIRECTORY H8.bin val-g13.bin
python3 -B scripts/diag/january_screen_audit.py --fixtures
```

The second command reproduces both failures and tests the replacement against them and a truncated file. It needs the cited branch commits locally. The [tree](https://github.com/dukky/rustduck/blob/20eacc54/research/table-tree/arms.py#L13) and [dynamic](https://github.com/dukky/rustduck/blob/ed84b04d/research/dynamic-layers/arms.py#L11) runners name only val-g13.bin as V. Shared rows explicitly combine g13 and g19. Record sizes and hashes, since the first file could have been assembled on a server. Score surviving exports separately on current g19 before escalating. Preserve the registered gate.

## Which decisions deserve another look?

| Decision | Assessment and smallest next step |
|---|---|
| [Dynamic layers](https://github.com/dukky/rustduck/blob/ed84b04d/docs/dynamic-layers-study-2027-01-01.md) | **Park lean l2. Keep shared s2 conditional.** One seed was run of the two specified. The earlier export borrow was repaired in 44ad14b2. Price the specific s2 variant with integrated lanes and byte output before building another architecture. See the arithmetic below. |
| [Tree and extra lanes](https://github.com/dukky/rustduck/blob/20eacc54/docs/table-tree-study-2027-01-02.md) | Fair to favour plain lanes. The extra link tied the separated control on H3 and its V interval crosses zero. A plant win does not imply chess value. The 400M head-only test is the right practical choice. It changes length, data and where lanes enter. If borderline, score the same head-only arm at 100M on train8 before blaming length. Compare ×1 with ×3 if the gain survives. Keep the untried geometries parked. |
| [Ranking inputs by frozen errors](https://github.com/dukky/rustduck/blob/fe7f561f/docs/net-pairs-2027-01-01.md) | Fair to close this ranking method. The known useful pawn input ranked 47/50 and lost on confirmation. The scale and split repairs were worthwhile. The shuffled comparison still needs qualification below. Never use this ranking to kill individual features. |
| [Pawn wings](https://github.com/dukky/rustduck/blob/c0eebd88/docs/wings-2027-01-01.md) | Shelving is fair. 0.23% ±0.14 barely missed 0.25%, but there was no matched twin for that form and the price is speculative. Revisit only with the faster encoder, single-product gates and matched twin if the plain lanes prove cheap. |
| Blended labels | Leave closed. OB 230 gave −2.1 [−5.7,+1.5], OB 257 after rescaling −3.9 [−10.6,+2.9]. Neither supports investment. The estimated difference between trials is −1.8 with roughly ±7.6 Elo at 95% assuming independence, so a small scale effect remains possible. The results do not warrant a new match. |
| OB 227 and 228 | Stop both for opportunity cost. The coarse rounding interval [−11.7,+8.3] still allows a material effect either way. “Finer rounding has nothing to win” was too definite. The −12.0 [−24.0,−0.1] result for 228 is well below the proposed +8. |
| [Teacher](https://github.com/dukky/rustduck/blob/1f1554fd/docs/teacher-net-2027-01-02.md) and [disagreement](https://github.com/dukky/rustduck/blob/724009ee/docs/disagreement-study-2027-01-02.md) | No later fixes on those branch tips to the fitted teacher or reverse-futility budget issues from the earlier review. Keep paid second opinions parked. If pursuing opposite-side evaluation, first correct the budget and independently repeat the exploratory +2.96% on fresh games. The old figure double-counts nested work. |

### The narrow reopening

At the study's optimistic 25 Elo per percentage point of loss, 61% retained per width doubling and 76 Elo per doubling of time, s2's 0.67% at 512 gives 10.22 Elo before time. To leave +3 needs **at most 6.8% extra time**. At 7.7% it leaves +2.1, at 10.1% about −0.3. The 4.2% price belongs to l2, whose quality gain is only 0.21%.

A second s2 seed of 0.79% could bring the two-seed mean to the bar at 7.7%. At 10.1% it would need 1.11%. If a cheap timing harness can reach 6.5% including lane maintenance on the target CPU, a second seed needs about 0.63%. That is worth checking. Hold matrix sharing fixed when scaling width. At the alternative 10 Elo calibration even the 6.5% route loses. Skip the multiple-query sweep for now, with those promised tests explicitly outstanding. A second seed measures training variation that resampling validation boards misses.

### The repaired ranking control still uses the wrong half for confirmation

[study2.sh lines 13–14](https://github.com/dukky/rustduck/blob/fe7f561f/research/net-pairs/study2.sh#L13) runs the real finalists with `--confirm` and the shuffled ones with `--only`. [study.rs lines 220–222](https://github.com/dukky/rustduck/blob/fe7f561f/tools/nnue-trainer/src/study.rs#L220) selects half 3 only for confirm. The shuffled numbers can be compared with the ranking half, where the finalists were selected. They cannot establish equivalence on the confirmation half. Donors also rotate globally by piece count, crossing fit and validation boundaries. No target labels are copied. If the mechanism matters, rotate within each partition and count, exclude the same game, use `--confirm "$L" shuffled` and bootstrap the direct real-minus-shuffled difference by game. Piece-count increases approximate game boundaries and can merge games. No reason to repeat the 50 fits for the spending decision.

## What the quick judge has actually earned

I reproduced the [published table](quick-look-2027-01-02.md) with [this calculation](../scripts/diag/january_screen_audit.py). There are **eight** short-to-end comparisons at 1/10 scale (r=0.914), **seven** with games. The two full-run examples do not establish a ten-run round-one correlation. One lacks round one and the still-training arm lacks its endpoint. The [all-pairs command](https://github.com/dukky/rustduck/blob/3a6c1ed3/research/net-pairs/card/run.sh#L8) uses four rounds of 1.70775 billion, not 2.3 billion. Record actual positions seen per checkpoint and the learning-rate schedule. Stopping a long schedule early differs from completing a compressed schedule.

I refit the proportional conversion on six rows at a time and predicted the seventh. Positive Elo means better at fixed nodes.

| Reading | In-sample r | Leave-one-out RMS error | Predicted through-blocker / actual | Predicted three facts / actual |
|---|---:|---:|---:|---:|
| First round | 0.848 | **7.11 Elo** | +2.3 / +9.2 | +17.6 / +4.5 |
| End of 1/10 | 0.970 | **3.98 Elo** | +8.3 / +9.2 | +11.8 / +4.5 |

The early model gets all six signs beyond ±7 right here, yet misses the proposed five-Elo RMS target. The 768 result gets the sign from just −0.01%. Among the five positive outcomes the early correlation is 0.58, a descriptive warning about ranking winners. Shared baselines, selection and few cases limit even leave-one-out. These are fixed-node predictions. Add measured time separately.

**Recommended study.** Use repeats of known nets to estimate seed variance. Freeze one forecast rule and checkpoint on those results. Reserve genuinely new families, including rejected-looking candidates, for an untouched prospective test. Forecast before reading their matches. Count how many affordable winners an early stop would discard, and guarantee a sample of early rejects completes training. Otherwise the system cannot discover its own false negatives. Keep changing targets, schedules and data mixes separate. For now use early readings to order the queue and retain the longer test for borderline decisions.
