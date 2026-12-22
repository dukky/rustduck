# Shared rows per king bucket and per band (`--factorise-levels`), 21-22 Dec 2026

Idea (net review of 21 Dec, section 5): the shipped kb16m-s4 net has 64 feature blocks (16 king buckets x 4
bands). `--factorise` trains one shared block F for all of them. This adds two levels: 16 blocks shared by
the bands and 4 shared by the king buckets, folded into the net at export. Branch `nets-shared-experts`.

## Structure in the shipped net (descriptive; does not show a gain)

`net/nnue.bin` unpacked; blocks and rows counted on val-g19 (1,051,838 positions, 2,103,676 perspectives).
Additive fits (global, + king, + band, + both) per feature row and column, by weighted least squares.

| share of the between-block weight variance explained by | row frequency weights | same, blocks shuffled (chance) | equal weight per seen row |
|---|---|---|---|
| king + band | 0.726 | 0.571 | 0.521 |
| king, after band | 0.335 | 0.332 | 0.320 |
| band, after king | 0.277 | 0.196 | 0.195 |
| left as block residual | 0.274 | 0.429 | 0.479 |

- The global block alone holds 83% of the weights' sum of squares (frequency weighted); king + band brings it to 95%.
- Most of the frequency-weighted fit is what chance gives, because a few blocks dominate the weights. The
  real structure is modest: a residual of 0.27 against 0.43 for shuffled blocks.

Perspectives per block (rows: band by faced material, 0 = 0-6, 3 = 28+; columns: king bucket 0-15):

| band | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 9976 | 21086 | 19371 | 14615 | 16948 | 36447 | 36037 | 38342 | 43304 | 82722 | 29895 | 65085 | 22070 | 49880 | 49265 | 37987 |
| 1 | 23080 | 75856 | 45090 | 31344 | 41371 | 61719 | 53050 | 49588 | 51154 | 63907 | 22838 | 28663 | 12513 | 12480 | 14175 | 13421 |
| 2 | 32510 | 155597 | 47102 | 72941 | 29471 | 37751 | 26738 | 20791 | 9500 | 6020 | 1144 | 540 | 235 | 69 | 116 | 50 |
| 3 | 10973 | 128063 | 28523 | 289948 | 4883 | 6841 | 13141 | 6240 | 601 | 560 | 12 | 28 | 7 | 0 | 2 | 0 |

The 14 blocks below 1,200 are starved (advanced kings against heavy material), but hold 0.16% of all
perspectives, so better weights there can hardly move an average loss. Search may visit them more often than games do.

**Shrinkage probe.** If rare rows were noisy from too little data, moving them towards the king + band fit would
lower held-out loss. It raises it (val-g19, shipped net 0.019015):

| rows moved | share of occurrences | 25% | 50% | 100% |
|---|---|---|---|---|
| seen 1-2,999 times | 30% | +0.000027 | +0.000284 | +0.001405 |
| seen 3,000+ times | 70% | +0.000039 | | |
| all | 100% | +0.000058 | | +0.001847 |

At full training length (68B samples) the residuals are signal, not noise. That is evidence against a large gain
at full scale. At 1/10 there is less data per block, so a 1/10 gain may shrink at full scale.

## Implementation

CPU trainer: `level_blocks`, `Fac::levels`, `levels_line`. CUDA: `adam_ft_l`, and K / M rows in `adam_catchup`.

Tested: gradients of every level against finite differences; batch trainer against the reference bit for bit
(portable, NEON, AVX2, AVX-512); the folded net gives the live trainer's loss exactly; `--ft-clip` keeps the
export within i8; both warm starts exact; checkpoint + resume bit-identical; flag off, CPU nets and checkpoint
byte-identical to main (`9578997a`, kb16m-s4 H256, 2M positions). The CUDA AdamW kernels were also run thread by
thread on a CPU against a naive reference (exact), before the GPU was available.

**Confound.** AdamW normalises each level's step, so weights whose levels agree can move up to 4 lr per step, against
2 lr with F alone. A gain could be partly an effective learning rate gain. If the 1/10 pair wins, a flat arm
at a higher learning rate would separate the two.

## 1/10 pair

Recipe of `cal10.sh` (6.831B samples, H1536, H1 32, pairwise, batch 16384, `--half`, lr 2e-4 -> 1e-6, WDL-skip 4,
lambda 0.5, one-bucket start `Hm1.bin`), but kb16m-s4 and split in 4 epochs for checkpoints. The older 1/10 nets are
kb16m, so the control is new. Gate, set before the runs: val-g19 better than the control by more than
0.00003 in both seeds, then 2,000 games at 200k fixed nodes.

**Result, seed 1 (22 Dec): the levels arm is worse on every set, so the gate fails. Seed 2 and games were not run.**

| net (seed 1) | val-g13 quantised | val-g19 | T80 March | pos/s | hours |
|---|---|---|---|---|---|
| control, flat `--factorise` | 0.018712 | 0.019353 | 0.023776 | 887k | 2.2 |
| `--factorise-levels` | 0.018794 | 0.019407 | 0.023819 | 770k | 2.5 |
| difference | +0.000082 | +0.000054 | +0.000043 | -13% | |

Scaling each net's output to its best loss leaves the val-g19 gap at +0.000052. The gap is about twice the seed gap of
0.00003 (measured at 1/30). One seed: evidence against the idea as built, not proof. On val-g13 the gap shrank as the
learning rate fell (quantised, end of each quarter: +0.000234, +0.000206, +0.000098, +0.000082). That fits the confound
above, too large an effective step, but this run does not test it.

If reopened: one arm with lower rates for the K and M rows, or for the whole net. Not recommended now: the
probe on the shipped net leaves little noise for sharing to remove at full scale.

## CUDA checks (GTX 1080 Ti, 22 Dec)

- Flag off: nets and checkpoint byte-identical to main (H1536 kb16m-s4 `--half`, 2 x 1.5M positions).
- Flag on: reruns identical; lazy = dense update (nets and checkpoint); `--ft-clip` export max 127.
- CPU against GPU epoch losses, 2 epochs: H512 equal to six digits, H1536 within 0.000001 (flag on), equal (flag off).
- FT AdamW 5.0-5.1 -> 8.2 ms per batch; whole batch 16.4-16.5 -> 19.5 ms (+19%).
- A first version of the check reported a pass wrongly: a NaN run loosened its limit. The numbers above are
  from the redone check, with fixed limits, before the arm started.
- **Bug in main, not fixed here:** the CUDA trainer gives NaN losses at H256 with the pairwise head and H1 32
  (main `9578997a` too). H512 and H1536 use another head kernel (`head_forward_g`) and match the CPU.

## Retry with matched update sizes (`--levels-lr`), 22 Dec

`--levels-lr F,K,M,W` multiplies each level's learning rate (default 1,1,1,1, bit-identical).

**Rule for the multipliers, written before any measurement.** Real shape (H1536, kb16m-s4, pairwise head, batch 16384) on the CPU
trainer (fp32), the same batches for every version, constant rate, 100 batches, steps 51-100 measured
(cut from 200 after a timing run took 9 s a batch; no size was read). Data: `pool8`, L1013 and T80 April cuts, 36% T80 as in the arm's mix. Three points: start `Hm1.bin` at 2e-4
(early); start `ctl-s1.bin` at 1e-4 (middle) and at 1e-5 (late), moments from zero for both versions. For FT row r, d_r = mean squared one-step change of
its folded weights and n_r = its occurrences in the measured batches. Size R = sqrt(sum n_r d_r / sum n_r): what the accumulators see.

1. One multiplier s for all four levels, so that the balance between levels stays as designed. (Lowering only K and M cannot
   match: at 0 they are the control, and every value above 0 adds to it.) s is set so that the geometric mean over the three
   points of R(levels) / R(control) is within 2% of 1, then rounded to 0.01.
2. Accept s if R's ratio is within 0.90-1.10 at each point, and within 0.80-1.25 (mean of the points) in every group of rows by the
   share of batches they occur in (under 1%, 1-10%, 10-50%, 50-99%, over 99%) that holds at least 1% of occurrences.
3. If 2 fails: F = W = a, K = M = b with b/a = 0.5, then 0.25, a matched as in 1; take the first that passes. If none does, no arm.

Not part of the choice, but reported: the net change over the 50 steps, blocks, and the control with a second seed. Losses are not looked at.

**Result: s = 0.53 for every level (`--levels-lr 0.53,0.53,0.53,0.53`).** The confound was large: unscaled, the four-level version moves a folded
weight 1.9 times as far per step as the control, close to the limit of 2, at every rate and for common and rare rows alike.

| size ratio, levels / control | early, 2e-4 | middle, 1e-4 | late, 1e-5 | mean |
|---|---|---|---|---|
| plain, one step | 1.887 | 1.893 | 1.919 | 1.900 |
| plain, net change over 50 steps | 1.830 | 1.810 | 1.886 | |
| 0.53, one step | 1.016 | 1.020 | 1.022 | 1.019 |
| 0.53, net change over 50 steps | 1.011 | 1.014 | 1.020 | |
| 0.53, rows in 10-50% of batches (0.3% of occurrences) | 0.962 | 0.965 | 0.967 | |
| 0.53, rows in 50-99% (4.7%) | 0.977 | 0.978 | 0.980 | |
| 0.53, rows in over 99% (94.9%) | 1.018 | 1.021 | 1.024 | |
| 0.53, blocks with at least 1% of occurrences | 0.975-1.036 | 0.980-1.042 | 0.979-1.047 | |

The control with a second seed is within 0.9% of the first (early point). Rule 1 and 2 pass; step 3 was not needed. Early and late points ran on the
desktop with the arm's own source list (shuffle buffer 1M records), the middle one on a server with cuts of `pool8`, L1013 and T80 April (36% T80).
Not covered: rates after long training with settled moments (the later points start from the finished control with fresh moments), and the
fp16 forward. With wd 0, one multiplier for all levels is the same as a lower learning rate for the FT weights only.

**Checks.** CPU: batch trainer against the reference bit for bit with multipliers on and off, every instruction set; K = M = 0 equals the flat
factoriser bit for bit. CUDA: the AdamW kernels run thread by thread on a CPU equal a naive reference exactly, dense and lazy, for multipliers
of 1, 0.53-like and mixed (lazy differs by up to 9e-8 with `--ft-clip`, which the README already excludes); leaving the multiplier out of the lazy
replay is caught. The built CUDA binary has not run on a GPU yet: the launcher's preflight compares it with the CPU trainer first.

**Next.** One 1/10 arm, seed 1, against `ctl-s1`. Pass: val-g19 <= 0.019323, then seed 2 with its control. Otherwise weight sharing is parked.
