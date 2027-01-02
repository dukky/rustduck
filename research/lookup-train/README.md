# Can the piece-specific lookup be trained? · 2 January 2027

**NOT PASSED** against the bar fixed beforehand (hard piece-specific form explains at least 60% of
planted fact (a) in 2 of 3 seeds, and 20 points more than the best other form). The first half is met
narrowly (60.7%, two seeds of three above 60), the second is not: every control does better.
Nothing here says anything about Elo.

Two things were learned about training:

* Training Q and R as indices that slide between neighbouring entries works badly. Even with
  perfect, fixed P and M it explains only 43% (random start) or 66% (distinct start).
* Training Q and R as 16-way choices (softmax, exported as the top choice, **same tables and same
  inference cost**) fixes most of it: 85.5% hard with learned P and M, 97.9% with perfect ones. This was tried after seeing the failure, so it is
  exploratory and does not change the verdict.

## Setup

`main.rs` is a standalone program, Rust std only, one thread, with hand-written gradients (checked
against numerical ones). Inputs are 709,695 real positions from the `val-g13` set, seen from the side
to move; stored scores are never read. Blocks of 4096 records: 70% train, 10% dev (picks the learning
rate), 20% test. Figures are the share of target variance explained on the test blocks.

Targets, fixed before training (`info` prints the rates; `oracle` check: 0 mismatches for hand-built
tables, so the hard form can hold (a) exactly):

| Target | Definition | Why | Mean / var / nonzero |
|---|---|---|---|
| (a) | Own N, B, R, Q, K on a file with no own pawn, and their knight or bishop covers a square fixed by the piece type (d5, e5, d4, e4, c5), summed over pieces | 8 files x 5 types = 40 (pawn question, minor question) pairs. Direct composition has only 16 P entries for all pairs | 0.53 / 0.71 / 0.35 |
| (b) | (own rooks + queens) x (own pawn on the c-file is absent) x (their minors do not cover c3) | Pooled P, M and a piece sum express it | 0.54 / 0.72 / 0.36 |
| alit | Own rook on a pawnless file and their minor covers that file's 7th-rank square | The literal example. Direct composition can express it (P can emit a code per file), so it does not need R | 0.12 / 0.12 / 0.11 |

Coverage ignores blockers (the M network sees only minors).

Arms, each feeding a 32-unit head. P and M are one-hidden-layer (32) networks on the pawns and on
the knights and bishops.

* **piece**: M[R_i[P[Q_i[j]]]], 16 lanes, about 34k parameters. Soft training interpolates between
  neighbouring entries; then rounding forward with the interpolation slope as the gradient. Scored hard.
* **direct**: w_i[j] x M[P[Q_i[j]]], 16 lanes, about 34k. Scored hard except the weights w and the head.
* **pooled**: a 32-lane accumulator, P and M vectors and their products, about 37k. Float.
* **plain**: a 48-lane accumulator over all pieces with 24 pair products, about 39k. Float.

The controls are float, which favours them. Every arm had its own learning-rate sweep (0.0003 to
0.1, one seed, 6M samples), then 3 seeds of 18M samples at the best rate.

## Results (hard, test blocks, mean and range over 3 seeds)

| Arm | (a) | (b) | alit |
|---|---|---|---|
| piece, as proposed | **60.7** (57.8 to 62.5) | 99.2 (99.0 to 99.4) | 38.3 (33.3 to 43.3) |
| direct | 87.6 (84.4 to 90.3) | 100.0 | 89.2 (85.2 to 93.7) |
| pooled | 96.8 (96.2 to 97.5) | 100.0 | 98.8 (98.4 to 99.4) |
| plain | 92.0 (91.0 to 93.9) | 100.0 | 95.6 (95.3 to 95.9) |

Soft to hard on (a), at the moment of switching (soft / hard), then the final hard score:

| piece variant | at switch | final | share of P / M outputs at 0 or 15 |
|---|---|---|---|
| as proposed (random start, half soft) | 64.9 / 53.5 | 60.7 | 0.62-0.73 / 0.46-0.56 |
| distinct starting codes | 91.1 / 67.8 | 67.0 (64.6 to 69.0) | 0.28-0.54 / 0.22-0.35 |
| longer soft phase (85%) | 71.5 / 43.2 | 62.9 (61.7 to 64.1) | 0.35-0.47 / 0.37-0.57 |
| temperature on the interpolation | 50.3 / 56.3 | 59.1 (57.7 to 61.3) | 0.77-0.83 / 0.41-0.53 |
| all three | 89.6 / 76.2 | 67.4 (65.7 to 68.4) | 0.05-0.10 / 0.01-0.23 |
| direct, for comparison | 91.0 / 78.6 | 87.6 | |

All three at 0.0003 and 0.003 (one seed) gave 64.3 and 68.1. No collapse: in the learned-P/M runs of
the piece arm on (a), all or all but one or two of the 16 values of Q, P, R and M were in use.

Perfect fixed P and M, learning only Q and R by sliding: 43.3 (random), 66.2 (distinct).

### Exploratory: Q and R as 16-way choices

Soft training uses the softmax mixture; the hard phase uses the top choice forward, straight-through.
Training has 16 times as many Q and R parameters; the exported tables are identical in size.
Rates swept from 0.003 to 0.1. The soft form is nearly exact (99.8), and the loss is at the switch to
hard, which the hard phase only partly wins back. Annealing the temperature made the switch gentler
but the final score worse.

| (a), 12M samples, distinct start | hard test | at switch (soft / hard) |
|---|---|---|
| P and M learned | 85.5 (84.6 to 86.4) | 99.8 / -43 (-139 to 13) |
| P and M perfect and fixed | 97.9 (96.3 to 99.3) | 99.99 / 7 (-30 to 44) |
| P and M learned, softmax temperature 1 to 0.1, soft 70% (one repair) | 75.5 (73.5 to 77.6) | 98.0 / 59 (52 to 73) |

## Controls

* Shuffled targets (a): piece -0.2, direct -0.6, pooled -6.1, plain -9.4, 16-way 0.0. Nothing leaks;
  the negative values are overfitting to noise.
* A random piece-square sum: plain lanes explain 100.0.

## What this does not show

* **The controls are too strong for the bar to separate anything.** (a) has only 40 combinations, all
  over five squares, and the pooled and plain forms learn it to over 90%, so no arm could have led
  them by 20 points. The test measures trainability, not whether the operation can do what others
  cannot. A fairer version needs many more (pawn question, minor question) combinations than the
  controls have lanes for, for example one square per piece square.
* One planted fact, one position set, small generators, no existing NNUE beside the new lanes, no
  quantised head, no search cost.
* The 16-way variant was not given a separate fixed bar, and it was not applied to the direct arm.

## Reproduce

Data: any file of 32-byte training records. `BKEY=12,2,82` is what `info` picks for (b).

```sh
rustc -O --edition 2021 -C target-cpu=native research/lookup-train/main.rs -o /tmp/lt
/tmp/lt DATA info
/tmp/lt DATA gradcheck
export BKEY=12,2,82
for p in sweep sweeplow main control repair diag extra catsweep cat cattemp; do
  python3 research/lookup-train/run.py /tmp/lt DATA OUT $p
done
python3 research/lookup-train/report.py OUT
```

The study used `nice -n 19` and two jobs at a time on an Apple Silicon laptop that was also running
other work. Runs with fixed seeds are deterministic.
