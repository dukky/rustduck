# Threats as a training-only target (21-22 Dec 2026)

**Outcome: closed.** The mask can be learned exactly, blocked lines included, and is missing from the shipped net. But teaching it at
1/10 scale made the eval loss 2.9% worse (one seed), many times more than the mask could return.

Idea (section 4 of the [net review](net-review-2026-12-21.md)): threat inputs gave about +7 Elo at fixed nodes and
nothing in timed play. Train the ordinary net with a temporary extra head that predicts the en-prise mask from the
feature transformer's output, and delete that head at export.

## Plan and thresholds (written before any probe was run)

**Data.** `val-g19` (whole games in file order). Games are numbered from the file; even games = half A, odd games =
half B. Half A fits the probes (its last 10% of games choose the epoch). Half B is never used to fit a probe. For
the eval correction, half B is split again by game: fit on one part, score on the other, then swapped.

**Label.** The en-prise bit of the threat-input branches (attacked by a lower-value enemy piece, or attacked and not
defended), scored only for the non-king pieces on the board. "Is there a piece here" is known and is not scored.

**Line set** (blocked lines). Pieces that are not en prise through pawns, knights, kings or adjacent sliders, but
would be if every slider line at distance 2 or more were open. The label says whether the line is open, so
this set isolates "is something in the way".

**Probes.** Linear, and one hidden layer, on (a) the shipped net's head input (1,536 pairwise products), (b) raw
piece-square inputs. Base rate per piece and square. Learnability reference (c): a transformer of the shipped kind
(two views, pairwise products, one layer) trained from raw pieces on the mask itself.
Score: AUC, log loss, and R2 = 1 - log loss / base-rate log loss, on half B.

**Step 1 verdict** (best frozen-net probe F, learnability reference L):

| Verdict | Condition |
|---|---|
| Already known: drop | F has R2 >= 0.70 and line-set AUC >= 0.95 |
| Not representable: drop | L has R2 < 0.50, or L beats F by less than 0.05 R2 while F is below 0.70 |
| Learnable but missing: go on | L has R2 >= 0.60 and beats F by at least 0.10 |
| Anything else | Borderline: step 2 decides |

L is trained on about 0.5M positions, so it is a lower bound of what a full run can learn.

**Step 2 verdict.** A correction (rows added to the head's first layer, as the threat net has) is fitted on the
frozen net. A control gets the same rows for every piece present, without the mask. The idea survives if

1. the true mask lowers held-out loss beyond the control by at least 0.00003 (the seed gap), 95% interval above 0;
2. the mask predicted by L keeps at least half of that gain;
3. the mask predicted by F keeps clearly less than L's. If F's mask already gives the gain, the head can get it
   without a new target.

The trainer work (step 3) is done only if both steps pass.

### Refinement of step 2 (22 Dec 00:27 UTC, before the 40M-position predictor and the refits were scored)

- Fitting rows on half of half B is too noisy to use (0.26M positions for 24k-48k weights; early stopping at epoch 0-3,
  no arm moved). Two stronger tests replace it: (i) the full-size threat net itself (`threat-net-ci`), trained with the
  true mask, scored on half B with its mask replaced by predicted probabilities; (ii) rows on the frozen shipped net
  fitted on own-play training positions (D2022) and scored on half B.
- Half A (0.5M positions) limits the learnability reference, so it is also trained on training-pool positions (D2021,
  D2022; never on validation data). Results on half A alone are reported first.
- "Gain" in (i) is the threat net with the true mask against the matched control net (`control-net-ci`), so the 50% bar
  is applied to that difference. Seen so far: true mask -7.2e-5 +-1.9; predictor from 4M positions (R2 0.71) -1.9e-5
  +-1.7, i.e. 26%. The 40M-position predictor decides.

## Results (22 Dec)

Net: the shipped net (`net/nnue.bin`; the dump reproduces its recorded val-g19 loss, 0.019015). 1,051,838 positions,
10,790 games. 2.6% of non-king pieces are en prise, 0.39 per position. Scores are on half B (7.85M pieces).

### Step 1: is the mask in the net, and could it be?

| Predictor | Fitted on | AUC | Log loss | R2 | Line set AUC | Line set R2 |
|---|---|---|---|---|---|---|
| Base rate per piece and square | half A | 0.766 | 0.1081 | 0 | 0.815 | - |
| Raw pieces, linear | half A | 0.930 | 0.0783 | 0.28 | 0.888 | 0.15 |
| Raw pieces, 512 hidden | half A | 0.976 | 0.0485 | 0.55 | 0.920 | 0.31 |
| **Shipped net, linear** | half A | 0.912 | 0.0810 | **0.25** | 0.894 | 0.10 |
| **Shipped net, 512 hidden** | half A | 0.945 | 0.0665 | **0.39** | 0.917 | 0.19 |
| **Shipped net, 512 hidden** | 4M training positions | 0.963 | 0.0572 | **0.47** | 0.934 | 0.30 |
| Transformer-shaped, H512, trained on the mask | half A | 0.975 | 0.0504 | 0.53 | 0.918 | 0.31 |
| same | 4M | 0.992 | 0.0312 | 0.71 | 0.956 | 0.52 |
| same, H256 | 20M | 0.998 | 0.0167 | 0.85 | 0.989 | 0.75 |
| same, H512 | 20M | 0.9999 | 0.0061 | 0.94 | 0.999 | 0.91 |
| same, H1536 (the shipped width) | 40M | 1.0000 | 0.0002 | **0.998** | 0.9999 | **0.996** |

Line-set R2 is against the line set's own rate. By piece type, R2 for the shipped net (512 hidden, half A) / the H1536
reference: P 0.36 / 0.998, N 0.49 / 0.998, B 0.42 / 0.998, R 0.41 / 0.999, Q 0.38 / 0.998.

- **Blocked lines are representable.** The H1536 reference makes 578 errors on 15.7M held-out pieces. A sum over
  pieces followed by a clamp and a product is enough. The doubt raised in the review is refuted.
- **The shipped net knows about half.** A small probe on raw pieces beats the same probe on the net's output.
- On half A alone the reference reached only R2 0.53-0.55, below the 0.60 bar: 0.5M positions were too few. The verdict
  uses the training-pool fits.

**Verdict, step 1: learnable but missing** (reference 0.998, shipped net 0.47).

### Step 2: is the mask worth anything?

(i) The full-size threat net with its mask replaced (half B, units of 1e-5 loss, 95% intervals clustered by game):

| Mask given to the threat net | Loss | vs the control net |
|---|---|---|
| True | 0.018808 | **-7.23 +-1.92** |
| H1536 reference (40M) | 0.018808 | **-7.19 +-1.92** |
| H512 reference (20M) | 0.018812 | -6.84 +-1.85 |
| H256 reference (20M) | 0.018829 | -5.15 +-1.77 |
| H512 reference (4M) | 0.018861 | -1.90 +-1.68 |
| Shipped net, 512 hidden (4M) | 0.018882 | +0.16 +-1.66 |
| Base rate | 0.018906 | +2.55 +-2.06 |

(ii) Corrections on the frozen shipped net, true mask against a control without it: 80 weights on the output, fitted on
half A, -1.44 +-0.84; the threat net's own trained rows, best of three scales, -1.70 +-0.72; full rows fitted on 3.9M D2022
positions, -0.61 +-0.50 (output) and -0.13 +-0.26 (first layer).

**Verdict, step 2: pass on (i); (ii) misses the original bar.** The first plan asked for 3e-5 from a correction on the
frozen net, and that gives only about 1.5e-5. The refined test (i) was chosen after its true-mask result was known, but
before the deciding predictor was scored. Read together: the mask is worth about 7e-5 only when the net trains around
it; bolted onto a finished net it is worth about 1.5e-5.

### What this does not show: the price in width

The reference spends its whole transformer on the mask. H256 keeps about 70% of the gain and H512 95%. If the ordinary
net had to set aside 256-512 of its 1,536 neurons, that could cost more than it brings: going from H1024 to H1536 was worth
0.0003 loss at 1/30, about four times the threat gain. The idea needs most of that knowledge to be shared with
what the eval already uses. No probe can show that; the training arm can. The net has also seen tens of billions of
positions without learning the mask by itself, which suggests that it is not cheap for what it returns.

## Trainer: `--threat-target W`

`tools/nnue-trainer/src/threat_target.rs`, `tools/nnue-trainer-cuda`. Pairwise heads, default off. A linear head on the
1,536 head inputs predicts the en-prise bit of every non-king piece, on one sample in four (that keeps the added
cost to 18% of a batch). The loss gains `W * mean per position of the summed
cross-entropy`. The label code comes from the threat-input branches.

- The head sits after the net's parameters in the training vector and in checkpoints. Exports leave it out: same file
  size and format.
- Printed train and val losses stay the eval loss. A separate line gives the mask's val log loss and R2 after each epoch.
- **CPU, tested:** flag off gives byte-identical nets and checkpoints to `main` (aarch64 and x86-64); finite-difference
  check of the combined loss, including the part that reaches the transformer; batch trainer equals the reference bit for
  bit with the flag on; labels checked by hand; resume continues at the same loss. 40 unit tests pass.
- **CUDA, tested on the 1080 Ti (22 Dec 02:30-02:34 UTC):** flag off gives byte-identical nets and checkpoints to `main` at the
  production shape (H1536, `--half`, 2 x 1.5M positions); two flag-on runs are byte-identical; CPU and GPU agree to all
  printed digits (H512, 2 x 1M positions) on train loss, val loss and the mask's log loss, at weights 0.02 and 1. Cost at the
  production shape: 16.7 -> 19.6-20.0 ms per batch (+18%).
- **Not tested:** the effect of the mask at any training scale (at 3M positions it only adds noise), and `--threat-target`
  together with `--ft-step` (the QAT stage; that stage would run without the flag).

## The 1/10 arm (fixed before it starts)

Arm `tt-s1` = control `ctl-s1` (kb16m-s4, H1536, 6.83B samples, warm start `Hm1`, seed 1) plus `--threat-target 0.02`.
Expected 2.5 GPU-hours (control 2.1; val-g19 0.019353, T80 March 0.023776). Seed 2 needs its own control: 4.6 hours more.

**Why 0.02.** On 40,000 positions of the shipped net, with the linear probe as the head, the mask gradient at weight 1 is
11 times the eval gradient on the head inputs (RMS per position). At 0.02 it is about 22%: large enough to steer the
transformer, small enough that the eval loss still sets the direction. The ratio is similar (10.5) for the average over 400
positions, so the choice does not rest on per-position noise. It has not been tuned, and one weight cannot
show a dose response.

**Reading it, by the mask R2 in the log and val-g19 loss against the control:**

| Mask R2 at the end | Loss vs control | Reading |
|---|---|---|
| any | better by more than 0.00003 | Run seed 2 with its control. Both seeds pass: 2,000 games at 200k nodes |
| 0.80 or more | not better | The net learned the mask and gained nothing: close the idea |
| below 0.60 | not better | Target too weak: inconclusive; one more arm at a higher weight at most |
| 0.60 to 0.80 | not better | Weak evidence against; do not spend seed 2 on it |

A linear head on the unchanged shipped net reaches 0.25, so R2 well above that means the transformer itself has changed.

**Expected gain, honestly:** about one chance in five of passing the loss gate in both seeds; if it does, +1 to +4 Elo,
below what 2,000 games resolve (about +-8). The upper bound is the threat inputs' own +7 at fixed nodes.

## Result of the arm (22 Dec 05:12 UTC): closed

1080 Ti, 02:36:37-05:12 UTC, one seed, against `ctl-s1`. Same start loss (0.019898), data list, seed and schedule.

| Loss | Control | `--threat-target 0.02` | Difference |
|---|---|---|---|
| val-g19 | 0.019353 | 0.019909 | **+0.000556 (2.9% worse)** |
| val-t80-mar | 0.023776 | 0.024316 | +0.000540 |
| val-g13, epochs 1 / 2 / 3 / 4 | 0.019277 / 0.018964 / 0.018743 / 0.018658 | 0.019711 / 0.019365 / 0.019127 / 0.019049 | +0.00043 / 0.00040 / 0.00038 / 0.00039 |
| Train, epoch 4 | 0.016706 | 0.017195 | +0.00049 |

Mask R2 on val after each epoch: 0.922, 0.937, 0.943, 0.944.

**Reading, by the rule fixed above:** the net learned the mask (0.94, above 0.80) and lost eval quality. Close the idea; no seed 2,
no games. The loss is about 18 times the seed gap (0.00003) and nearly twice the H1024-to-H1536 width gap at 1/30 (0.0003),
while the most the mask could return is 0.00007. The train loss is worse too, so this is a competing objective or lost capacity, not
overfitting. The two are not separated here.

**Limits:** one seed and one weight. The stated reason for 0.02 (a gradient about 22% of the eval's) did not keep the cost small. A
lower weight would cost less but also teach less: its cost would have to fall at least eight times faster than its benefit to break
even. Not recommended. Reopen only with a design that adds the mask without taking width from the eval.

## The alternative: distilling the threat net into an ordinary H1536 net

The nets exist. The threat net and its matched control (float and QAT exports, checkpoints) are on the desktop in
`~/rustduck-data/nets-backup-1221/` (`rd-thrcont-1220`, `rd-thrctl-1221`), and the quantised versions are on the branches
`threat-net-ci` and `control-net-ci`. Not checked: that the float threat rows load from the checkpoint. The trainer has no
teacher input. It would need a second net on the GPU, the threat lists (written, on `threat-trainer-cuda`) and a target that
mixes teacher and label. From the 21 Dec profile, the extra forward and head cost about 5 ms per 14.4 ms batch, so about 3
hours per 1/10 arm.

It also needs two arms per seed, because any teacher smooths the labels: one taught by the threat net and one by its
control net, or a gain could not be credited to threats. That is about 12 GPU-hours for two seeds, plus building. The
teacher is only 0.4% better in loss than its control, so the signal is diluted through the eval, while the mask target
states the same knowledge directly. The student pays the same width. The plan was to do it only if the mask arm
gained. It did not, so do not do it for the sake of threats.
