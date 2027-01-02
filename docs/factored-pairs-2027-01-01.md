# Factored pairs (1 January 2027)

**Verdict (23:35 UTC): no pass; parked.** Two products a lane keep 57% (H) and 48% (V) of what a table of all pairs gains; the bar was 70%. By the letter this lies between the bars, and the coordinator chose not to spend the one change allowed there.
About three quarters of even that gain is not pairs: the same numbers without a product gain 0.69 / 0.60%, and no extra numbers at all, just larger steps for the piece rows, 0.61 / 0.46%. One seed throughout.
**The larger steps do not last** (2 January, section 3): a gain at 100 million positions, a loss of 0.33% at 400 million. Nothing to change in the big nets' recipe.

Branch `factored-pairs-0101`, from `net-pairs-0101`. The idea is the one in `docs/bets-review-pairs-2027-01-01.md`, "Next architecture experiment"; the nets to compare with are in `docs/net-pairs-2027-01-01.md`.

**Question.** Every pair of men as an input gains 1.6% of held-out loss in a small net, but its table costs 9 to 20% of time. Does a form that only touches the men that moved keep that gain?

## 1. Design and rule (written before any net of this study was trained)

**Form.** Each man (own or enemy, kind, square, as the side sees the board, its king on files a to d) has for each of 64 lanes (32 of each half, the same free columns that the pairs used) two signed numbers a and b. b is zero for pawns, so that pawn with pawn is left out.
With A = sum a, B = sum b, D = sum ab, the lanes get P = (A B - D) x 255/256 before they are clipped. That is the sum over all pairs of (a_i b_j + a_j b_i). `fac2` has two such products a lane, added up.

**In whole numbers, as an engine would hold it:** a and b signed bytes (+-127); d = ab/16 rounded (ab/32 over both products for `fac2`), which keeps every sum of 32 men in 16 bits; P = (sum AB - 16 K D + 128) >> 8, worked out in 32 bits and cut to 16.
One pair can move a lane by 126 of 255, as much as a row of the table could. Every loss reported is that of the rounded net in exactly this arithmetic.

**Start.** a and b random in +-0.03 (+-8 of 127), so that P starts near 2 of 255. The random numbers are a stream of their own: the rest of the net starts as the control does. Step: Adam at the net's rate.

| Arm | What | Extra weights |
|---|---|---|
| `base` | the control again; must give the finished net's numbers | |
| `fac1`, `fac2` | one, two products a lane | 98,304; 196,608 |
| `w288` | 32 more ordinary columns (16 in each half), which are free columns of the same kind | 196,608 (and the head's) |
| `lin1` | the numbers of `fac1` in the same place without the product, P = A + B | 98,304 |

`lin1` can say nothing that the net's own rows cannot say (the factoriser's rows are the same inputs), so it should gain about nothing. It shows that no gain comes from the plumbing. `w288` is the real rival: ordinary lanes with as many weights as `fac2` and twice as many as `fac1` (16 more columns do not fit the trainer's tiles), so it is strict towards `fac1`.
It is no rival at equal time: `fac1` changes 192 sums for each man that moves, `fac2` 320, `w288` 32. That belongs to step 2.

**Recipe:** 256 columns, 100 million positions, one in three of `train3`, seed 1, all as the finished nets. Judged on H, H3 (H without the 1.1% of positions that are in the training data) and V, at the best scale. H and V against the published numbers; H3 for the gain by men.

**Gain to keep** (H / V): control 0.025902 / 0.021743, all pairs without classes 0.025479 / 0.021394: +1.63% / +1.61%.

**Rule.**
- **PASS:** `fac1` or `fac2` keeps at least 70% of that on both H and V (+1.14% / +1.13%), **and** clearly beats the plain control of its size: more gain than `w288` and than `lin1` on both sets, with the 95% interval of the difference on H above zero. Then a second seed of that arm, the control and its plain rival.
- **CLOSED:** both keep under 35% on both sets (+0.57% / +0.56%).
- **Between** (also: 70% kept but no clear win over the plain control): one change of my choice, more lanes or factors on king-relative squares, then decided by the same bars.

**Expected** (guesses): `fac1` keeps 30%, `fac2` 40%. 15% for a pass. Against it: the net already multiplies clipped columns with each other, and 64 products a side stand against 294,528 free rows.

**Doubts known beforehand.** One seed: the intervals speak for the positions, not for the luck of a training. Small nets flatter inputs: the pairs lost a quarter to a third of their gain from 128 to 256 columns.

## 2. Log

- 20:15 UTC, before any net: with the switch off this build and the trainer of `net-pairs-0101` (095d5e01), both built on `madrid`, write the same bytes after 2 million positions of `train3`. The sixteen data files equal those on `nuremberg` by checksum. So the control is the finished net itself (`old:base`), and `base` is not trained again.
- Order set by the coordinator: `fac2`, `fac1`, `w288`. `lin1` is left out: batch loss, slopes and files of the plumbing are covered by the tests. The rule's second half is then the win over `w288` alone.

### After the review, before any net of 100 million positions (this replaces the rule of section 1 where they differ)

The reviewer found the code correct, and trained 256-column nets on 12 million positions (one seed, gain on V over the base). The factors' own rate decides much there: `fac1` at 0.3, 1, 3, 10 times the net's rate gains 0.3, 2.6, 6.5, 9.0%. **The control without the product gains as much or more:** `lin1` 4.2% at x1, 8.6% at x3. `w288` 0.5%, the pairs' table 10.3%.
So in short runs most of this gain is faster learning of plain piece-square facts, not pairs, and my sentence that `lin1` should gain nothing is wrong there. Whether it lasts to 100 million is what these nets show.

- New switch `--fac-rate R`; at 1 it writes the same bytes as the reviewed build (6c97d6e4), and with everything off still those of the old trainer.
- **Arms** (coordinator's order): `fac2r3`, `lin1r3`, `fac1r3` (three times the net's rate), then perhaps `fac2r10` (with `lin1r10` beside it) if x3 does better than the short runs at x1 suggest, `w288` last. No x1 arms.
- **PASS:** a factored arm keeps 70% of the pairs' gain over the control on H and V (+1.14 / +1.13%), **and** clearly leads `lin1` at the same rate: ahead on both sets, the 95% interval of the difference on H above zero. `w288` is shown beside it and decides nothing.
- **CLOSED:** every factored arm keeps under 35% on both sets, or none beats `lin1` at its rate on H.
- **Between:** one change of my choice, as before.
- **Free values.** `fac1` and `lin1` store the same 98,304 numbers (768 men x 64 lanes x 2, b of pawns fixed at zero). In `lin1` only their sum counts, so it has 49,152 that matter. `fac2` stores twice as many; a plain form with as many parts would hold the same 49,152 sums, so `lin1r3` stands beside `fac2r3` too. The two parts of `lin1` move together, so its sum learns at up to twice the stated rate: that favours the control.
- **By-product.** `lin1` holds nothing that the piece rows cannot hold. If it still gains at 100 million positions, our piece rows learn too slowly: a line of its own for the big nets' recipe.

### 22:27 UTC, three times the rate, seed 1, 100 million positions: between the bars

Gain over the control, and the share of the pairs' gain. Intervals are for the positions only, not for the luck of a training.

| | H | V | Share H / V | H over `lin1r3` | V over `lin1r3` |
|---|---|---|---|---|---|
| all pairs, table | +1.63% [+1.44, +1.84] | +1.60% [+1.02, +2.12] | 100% | | |
| `fac2r3` | +0.94% [+0.77, +1.11] | +0.77% [+0.33, +1.21] | 57 / 48% | +0.24 [+0.09, +0.40] | +0.17 [-0.24, +0.59] |
| `fac1r3` | +0.68% [+0.52, +0.84] | +0.43% [+0.00, +0.86] | 42 / 27% | -0.01 [-0.17, +0.14] | -0.17 [-0.57, +0.21] |
| `lin1r3`, no product | +0.69% [+0.53, +0.87] | +0.60% [+0.19, +0.98] | 42 / 37% | | |

| Gain by men, H3 | 3 to 12 | 13 to 24 | 25 to 32 |
|---|---|---|---|
| all pairs, table | +4.07% | +1.75% | +0.51% |
| `fac2r3` | +1.54% | +1.23% | +0.37% |
| `fac1r3` | +1.05% | +0.97% | +0.22% |
| `lin1r3` | +1.89% | +0.80% | +0.08% |

- **No pass:** the best arm keeps 57 and 48%, the bar is 70%. **Not closed:** `fac2r3` keeps over 35% and leads its control on H.
- **Most of the gain is not pairs.** One product adds nothing over the control without it. Two add 0.24 points on H, a seventh of what the table gains, with one seed; `fac2` also has twice the numbers.
- **The piece rows learn too slowly** at this length: `lin1r3` holds nothing that they cannot hold, and gains 0.69 / 0.60% after 100 million positions. Nothing here says it lasts at the length of a full net.
- This may touch the pairs' table too: part of its 1.6% could be the same faster learning. Its twin (pairs of another position) lost loss, which speaks against, but the twin cannot carry facts about single pieces either, so it does not test this.
- **The one change** would have been ten times the rate; the coordinator dropped it (22:30 UTC, the product itself adds too little). It was not run.

### 22:45 UTC, the linear control folded into the ordinary piece rows (no training; the check proposed in `docs/codex-progress-2027-01-01.md`)

`fold.py` adds the extra part L of `lin1r3` to the same man's row in each of the eight king buckets, on the same 64 lanes, in whole numbers. The result is an ordinary net. Before anything is cut it gives the same output, byte for byte, on all 709,695 positions of V. So side, orientation and lanes are right, and L is indeed nothing but piece rows.

| Loss (control: 0.025902 / 0.025966 / 0.021743) | H | H3 | V |
|---|---|---|---|
| `lin1r3`, folded, 16 bits, nothing cut | 0.025723 | 0.025785 | 0.021612 |
| cut to +-127, as the engine's bytes need | 0.031631 | 0.031753 | 0.027827 |
| cut, but queens in 16 bits | | | 0.022406 |
| cut, but queens, rooks, bishops, knights in 16 bits | | | 0.021616 |

- **The gain does not survive the cut**: 22% (H) to 28% (V) more loss than the control. 15.9% of the numbers on these lanes leave the byte, up to 381: 42 to 47% for queens, 12 to 19% for rooks, bishops and knights, under 3% for pawns and kings.
- All of it is kept if only the rows of queens, rooks, bishops and knights may be larger than a byte on these 64 lanes.
- The control itself hardly touches the limit: under 0.5% of any kind's numbers stand at 127 on these lanes. Its weights are simply smaller (mean 25 to 45). So either it learns too slowly to get there, or these sizes only pay beyond the limit. That is what the next net asks.
- A net trained inside the limit may do better than one cut afterwards: this table does not say that bytes cannot hold the gain.

**`fast3`** (one net, seed 1): no extra numbers. The shared piece rows F step seven times as far on these lanes (pawns four times): as far as F and both parts of `lin1r3` together, whose slopes are the same. It differs from `lin1r3` only in the ordinary limit and in a step in every batch.
Read, fixed before it runs: it gains at least 70% of `lin1r3`'s 0.69% on H (+0.48%) with V of the same sign: the learning rate. Under 35% (+0.24%): the freedom beyond the limit. Between: both.

Aliasing fault in the trainer (workers took the whole state exclusively): mended, same bytes as before for `fac2r3` and for the switch off. `allpairs.rs` has the same pattern and is untouched.

### 23:30 UTC, `w288` and `fast3`, seed 1; the end

| Gain over the control | H | V | H3: 3 to 12 men | 13 to 24 | 25 to 32 |
|---|---|---|---|---|---|
| all pairs, table | +1.63% [+1.44, +1.84] | +1.60% [+1.02, +2.12] | +4.07% | +1.75% | +0.51% |
| `fac2r3` | +0.94% [+0.77, +1.11] | +0.77% [+0.33, +1.21] | +1.54% | +1.23% | +0.37% |
| `fac1r3` | +0.68% [+0.52, +0.84] | +0.43% [+0.00, +0.86] | +1.05% | +0.97% | +0.22% |
| `lin1r3` | +0.69% [+0.53, +0.87] | +0.60% [+0.19, +0.98] | +1.89% | +0.80% | +0.08% |
| **`fast3`**, larger steps only | **+0.61%** [+0.45, +0.80] | **+0.46%** [+0.08, +0.84] | +1.59% | +0.77% | +0.04% |
| `w288` | +0.01% [-0.16, +0.20] | +0.05% [-0.45, +0.51] | +0.26% | +0.09% | -0.18% |

- **`fast3` keeps 88% of `lin1r3`'s gain on H** (bar fixed before: 70%), V of the same sign: by that rule it is the learning rate. `lin1r3` leads it by 0.08 [-0.04, +0.21] on H: no sign that the room beyond the byte matters in these nets. The net is an ordinary one, all within bytes.
- So cutting `lin1r3` afterwards lost the gain, and training inside the limit keeps most of it.
- Thirty-two more columns gave nothing: these nets are not short of width at this length.
- **Over `fast3`** the product of `fac2r3` is worth 0.32 [+0.15, +0.50] on H and 0.31 [-0.15, +0.75] on V; the pairs' table 1.02 [+0.83, +1.21] and 1.14 [+0.64, +1.63]. So up to a third of the table's gain could be this faster learning. Not measured: the table on top of `fast3`.
  Any small-net test of an input that overlaps with the piece rows should use a control that has learnt them properly.
- `fast3` was scored on the Mac with the same build; its evaluation on the server stopped at a check of mine that asked for `--factorise` (removed).

### What it means for the big nets' recipe

They train differently: 6.83 billion positions at 1/10 scale instead of 0.1, from a warm start, at 2e-4 instead of 1e-3. Positions times rate is some 14 times as much. Sizes of the piece weights (share at the byte's limit of 127):

| Net | Queens | Rooks, bishops, knights | Pawns, kings |
|---|---|---|---|
| 256 columns, control (the 64 lanes) | 0.1 to 0.3% | under 0.1% | 0 to 0.1% |
| 256 columns, `fast3` (the same lanes) | 2.5 to 3.6% | 0.2 to 1.0% | 0.1 to 0.2% |
| 1,024 columns, `pf-s2` | 10 to 20% | 2 to 8% | 2 to 6% |

The big net's piece rows have already gone further than `fast3`'s, so slow learning is probably not their trouble, and for queens the byte itself may be. Both are readings of weight sizes, not tests.

**Proposal**, cheapest first:
1. No card: control and `fast3` on `madrid`, four times as long (400 million positions, `train8`'s data for it), about 3.5 hours for both. If the gain halves or worse, leave the big recipe alone.
2. Only if it lasts: one arm at 1/10 scale on the card, the shared piece rows at three times the step on all columns, everything else and the seed as `pf-s2`, which is its control: about 2.8 hours and a small switch in the CUDA trainer. Final loss decides; a lead after the first epoch does not count, as faster learning always leads early.
3. Separate, for the byte's limit: no-training check first, the share of evaluations in which a queen's row at the limit feeds an unclipped lane. Wider queen rows would cost the engine something only when a queen moves, is taken or the king changes its block.

## 3. Does it last? (fixed at 23:35 UTC, before any of it ran)

`long.sh` on `nuremberg`, in the night, after the MCTS run there: the control and `fast3` on **400 million positions**, seed 1, 256 columns, `train8` (one position in eight a pass, four passes, none twice; the 950 million positions of net-pairs' `s8`). Recipe and rates as before, the schedule stretched over the whole length.
Scored on H, H3, V and H8 (H without the positions that are in `train8`). If both are in by 05:00 UTC: seed 2 at 100 million, the pair on `train3`, and `fast3` on `train8` beside the finished control of that seed and data, so that the shorter length is known on the longer run's data too.

**Rule:** `fast3` gained +0.61% on H at 100 million. At 400 million: +0.30% or less on H8, or no gain on V: it does not last, stop, leave the big recipe alone. More: prepare the switch in the CUDA trainer and the arm at 1/10 scale (shared piece rows at three times the step on all columns, against `pf-s2`) for a review; nothing runs on the card before that.
Should seed 2 at 100 million give another size than +0.61%, half of the mean of the 100 million runs takes the place of 0.30.

### 2 January, 02:20 UTC: it does not last. Stop

Gain of `fast3` over its control, `nuremberg`:

| Positions | Seed, data | H | H8 | V | H3: 3 to 12 men | 13 to 24 | 25 to 32 |
|---|---|---|---|---|---|---|---|
| 100 million (yesterday, `madrid`) | 1, `train3` | +0.61% [+0.45, +0.80] | | +0.46% [+0.08, +0.84] | +1.59% | +0.77% | +0.04% |
| 100 million | 2, `train3` | +0.44% [+0.28, +0.60] | +0.44% [+0.27, +0.59] | +0.09% [-0.33, +0.54] | +1.53% | +0.30% | +0.15% |
| 100 million | 2, `train8` | +0.39% [+0.22, +0.55] | +0.39% [+0.22, +0.55] | -0.05% [-0.40, +0.30] | +0.98% | +0.56% | -0.03% |
| **400 million** | 1, `train8` | **-0.33%** [-0.50, -0.14] | **-0.33%** [-0.49, -0.16] | -0.27% [-0.65, +0.16] | -0.37% | -0.30% | -0.34% |

- By the rule (at most half of the mean of the 100 million runs, 0.24% on H8, or no gain on V): **stop**. No switch in the CUDA trainer, no arm on the card. The big nets train far longer still.
- At 100 million positions larger steps are a head start, seen on H in all runs; on V the second seed shows none. With four times the positions the control has passed them. Its loss on H at 400 million is 4 to 5% lower than at 100 million, so these test nets are far from finished at their usual length.
- **What this says about small-net tests:** at 100 million positions, a gain of up to about 0.6% in H can be a head start that later turns round. An input that overlaps with the piece rows should be read at 400 million too. The pairs' table (+1.63%) is larger than any head start seen here, but its size at 400 million is not known.
- One seed at 400 million; the intervals cover the positions, not the luck of a training.
