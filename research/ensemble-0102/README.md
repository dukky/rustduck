# Shared-network ensemble, 2 January

**Park auxiliary supervision of two halves of one head.** The 25% treatment made deployed loss worse on every seed on both Rustduck sets. The halves separately got better. Their average lost a useful part of the disagreement. This is a negative screen for [the proposed recipe](../../docs/root-compiler-2027-01-02.md), with no change to the engine. No games or GPU time warranted.

## Results

Mean of per-seed percentage changes in quantised loss relative to the corresponding ordinary seed. **Positive means worse** here. The reporting script prints the opposite sign for gains. The ordinary means were 0.0397443 on g19, 0.0389670 on g13 and 0.0335495 on March across three seeds.

| Training | Seeds | g19 | g13 | T80 March |
|---|---:|---:|---:|---:|
| Fixed halves, 25% | 3 | +0.479% | +0.466% | +0.054% |
| Shuffled halves, 25% | 3 | +0.030% | +0.164% | −0.009% |
| Fixed halves, 2.5% | 3 | +0.136% | +0.181% | +0.067% |
| Separate score and result targets | 3 | +0.800% | +0.842% | +0.229% |
| Separate paths, ordinary loss | 2 | +1.102% | +1.362% | +0.060% |
| Separate paths, fixed halves at 25% | 2 | +2.244% | +2.134% | +0.103% |

For fixed 25% the g19 seed changes were +0.054%, +0.113%, +1.269%. One seed explains most of the mean. Removing it still gives no win. Mean absolute disagreement fell from 168 to 33 cp. The separate half losses fell from 0.04267 and 0.04195 to 0.04016 and 0.04022. The whole model went from 0.03974 to 0.03993. The common bias and skip alone still lost badly at 0.08714. A shared representation can learn to reproduce its own answer twice. There is no evidence here that this reproduces two independently useful estimates.

**A real ensemble still has value on this sample.** Averaging independent baseline logits for seeds 1+2 and 1+3 reduced g19 loss by 3.77% and 3.91% against average component loss. Both beat the better component too. These comparisons share seed 1 and double inference. [Averaging the two epoch snapshots](epochs.csv) of a single run lost 3.0–3.7% against its final output. The first epoch was much weaker. This does not test two converged checkpoints.

The useful remaining question is where independence has to begin. If revisiting, first freeze one mature feature transformer and train two complete downstream heads from independent starts. Compare their free average against equal-sized single heads and two wholly independent nets. If the gain vanishes with shared features, abandon head-only designs. If it survives, price a shared transform with two smaller heads against a single equally expensive one. That changes inference and is outside the original constraint.

This is 19 distinct small training runs, excluding no-op checks, and eight continuations on the champion's frozen features. The end-to-end runs are narrow, use one training subset and omit king buckets and attack rows. Three seeds cannot bound small effects. There was no full production retrain, scale correction or Elo measurement. No conclusion about all ensemble methods follows.

## Screen design

Screen specified before validation. Reuse the first 4,194,304 records of the local January T80 Lc0-labelled training subset, two epochs, width 128, eight output buckets, ordinary piece inputs, pairwise skip head. Keep the final quantised exports. The reference is the unmodified CPU trainer with identical settings. Require byte identity with the patched trainer at zero weight. Three matched initialisation and shuffle seeds.

Primary comparison is the mean relative loss reduction across seeds on all val-current (g19) positions, lambda 0.5. Secondary sets are g13 and T80 March. No scale fit. Advance if the mean exceeds 0.2% on g19, positive on at least two seeds and on March on average, and better than reshuffling the halves by board. Screen only. An average of independent baseline logits diagnoses available headroom. Report the losses of both individual halves and the common path. Training logs show deployed training loss, not the auxiliary objective. No validation passed to train, so its validation fields are NaN by design.

Exploratory follow-up chosen after seed 1 g19. Fixed halves strongly agree, so give each a different job. One auxiliary target is WDL and the other is sigmoid(score / 400). Keep the main blended target, 25% total auxiliary weight, data, seeds and gate unchanged. This tests specialisation with the same inference logit average. Unlike predicting the same target twice, this can require the halves to disagree.

Second exploratory follow-up. Split the nonlinear paths one layer earlier by blocking cross-group W2 connections. Eight of the 15 nonlinear first-layer channels feed one group of 16, seven feed the other. The feature transformer, pair inputs and linear skip stay shared. Compare structural separation with and without fixed 25% auxiliary loss against ordinary dense training. First two seeds for screening, third if competitive. Same export and inference operations.

Finally, repeat fixed training at 2.5% weight on three seeds. This was added after the full-size continuation suggested a weaker penalty might help. All follow-ups reuse validation. The gate above applies to the original arm. Treat additional comparisons as exploratory.

## Objective and checks

For a logit y equal to the common biases and linear skip plus all 32 final terms, form d as the sum of even terms minus the sum of odd terms. Give the original prediction weight 1−α and the two predictions y+d and y−d weight α/2 each. Each member therefore gets the whole common path and twice its own terms. Their mean logit is y. Loss is squared probability error after sigmoid. Shared parameters receive the common gradient through the skip and the appropriate group gradients through the hidden paths. No extra units, output scaling, inference flags or file changes.

The shuffled control assigns one neuron of each adjacent pair to each half using a deterministic hash of the position's features. It changes only training. The reported half scores and gaps always use even/odd groups for comparison across all nets. The structural control masks W2 after each update, including the last.

The gradient test covers both signs, a shuffled mask, distinct targets, the output biases and the linear skip. The patched trainer with auxiliary weight zero reproduced the original seed 1 export exactly, also checked on the final build using two threads against three. The ordinary eval command agreed with the diagnostic on fixed seed 1 (0.039734). The faster transposed scoring path produced identical block sums to scalar on g19 base 1. All 44 active release trainer tests passed, two ignored. The experiment ran on a shared CPU, one to three trainer threads. No speed claim.

## Full-width continuation

Use the embedded 1,024-column net and its actual attack rows at a21c76ed. In a scratch build, extract the 16 first-layer outputs including the skip from real boards. For each of two disjoint 524,288-record training slices, restart from the same champion and update only W2, b2, W3 and b3, one sequential pass in batches of 2,048 with Adam and linear decay from 0.0003 towards 0.00003. Round the trained parameters to the engine's 1/8192 grid. The before-training head calculation is checked against the deployed forward path on all 2,097,152 held-out examples to 0.00003 logit before adding the common output bias. No centipawn rounding. The centered variant subtracts the initial mean d in each material bucket, estimated on the first 32,768 training examples. Only the auxiliary targets see this adjustment.

[Full-width loss data](champion.csv). Each number below is excess loss versus ordinary continuation on the same slice. Positive is worse.

| Auxiliary treatment | g19 slice A / B | March slice A / B |
|---|---:|---:|
| 25% fixed | +0.223% / +0.215% | +0.249% / +0.246% |
| 25% centered | +0.061% / +0.030% | +0.069% / +0.057% |
| 2.5% fixed | +0.012% / +0.008% | +0.006% / +0.004% |

Both slices use the same first 1,048,576 validation positions from each domain. Ordinary continuation itself improved March and worsened g19 versus the untouched net. The matched difference isolates the additional training pressure. A frozen trunk cannot learn new features or reorganise where they live.

## Reproduction

Run `python3 research/ensemble-0102/report.py` for the [per-seed results](summary.csv). The report prints loss reduction, positive for improvements. Its independent pairs compare the loss of the mean logit with the average of the two component losses. For a fresh rebuild, point DATA at the existing project data directory and run `bash research/ensemble-0102/reproduce.sh` in an unused checkout of the research branch. It assembles the steps run individually for this study. The full wrapper was syntax checked. No data or trained weights are committed. The training prefix hash is checked before running. Source is the Lc0-labelled side of the January test80 relabel study. The separate held-out March file is only scored. See [data credits](../../CREDITS.md).
