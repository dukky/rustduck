# Shared rows for the attack relations, on the card (2 January 2027)

Branch `rel-shared-cuda-0102`, from the trainer that made `pairs-s2`. Follows section 5g of `docs/net-pairs-2027-01-01.md` on `net-pairs-0101`.
**Nothing is trained at 1,024 columns yet.** Engine and net file stay as they are.

## What it does

`--rel-shared [--rel-ridge K]` with `--rel full`, on both trainers. The 75,040 relations fall into 2,600 groups: same attacker, same victim (kind and side of both), same step between them.
Each group has a row. What the forward pass reads is `clamp(own row + group row)`; the file holds that sum, rounded, within a byte.

**Carried over from the recipe that gained on the CPU** (`--ap-rel --ap-shared --ap-ridge 100000` there):

| Part | Here |
|---|---|
| shared rows, slope = sum of the group's slopes, one step a batch after the own rows, same rate | yes |
| step size for each row: Adam only when the row occurs, its own count of steps | yes, own and group rows |
| hold-back (regularisation): a row is drawn to its group's as if seen K times there | yes, `--rel-ridge 100000` |
| limit: own row, group row and their sum within +-127 | yes |
| a relation never seen in training is written without its group's row | yes |
| pawn pairs and all other rows | ordinary steps, as there |

**Not the same:** with `--half` the card reads the sums in half precision (the pieces' rows always were); the base has wide pawn pairs and no file facts; and the 1/10 recipe starts from a small trained net
at rate 2e-4, where the CPU nets started from nothing at 1e-3.

**Checkpoints:** own rows where they were; group rows and counts in `<checkpoint>.shared`. A trainer without the switch refuses such a checkpoint.

**Kernels** (`kernels.cu`, last section; host side `src/shared.rs`): no atomics. A block alone writes its row; kernels of one stream run in order. Barrier, read-only loads and grid limits as in NVIDIA's CUDA C++
Programming Guide 12.8, sections 7.6, 7.10 and the table of limits.

A bug fixed on the way, known from `net-pairs-0101`: heads at widths that are no multiple of 512 read unset memory on the card. It never touched 1,024 columns.

## Checks (`research/rel-shared-0102/check.sh`)

All passed on the GTX 1080 Ti, 11:45 to 12:01 UTC, at 1,024 columns with pawn pairs, program built from 9f87ad3d.

| Check | Result |
|---|---|
| switch off against the trainer that made `pairs-s2` | same bytes, three settings |
| sums, slopes | card against processor: at most 4e-6 apart of 3 |
| steps of own and group rows, counts, hold-back (also 100,000 times as strong, so that it shows) | none of 17 million values beyond 2% of a step |
| merged rows where the limit binds | at most 3e-5 apart (half precision; one unit of the file is 4e-3) |
| CPU trainer, 24 batches at a high rate, limit 20 | 91% of all values within one unit; the same check gave 97% for pawn pairs alone |
| every variant of the kernels, a second run, checkpoint read back after each of three epochs | same bytes |
| the file against own row + group row, by a script with its own numbering (`fold.py`) | 6.0 million values, none off, none beyond the limit |
| engine `pawn-pairs-engine-0102` against the trainer, 5,001 positions | mean 0.25 cp, most 0.50: rounding only |
| our CPU form against the CPU trainer of `net-pairs-0101`, 40 batches, three strengths of hold-back (`cross.sh`) | at most 0.7% of values differ, nearly all by one unit |
| CPU unit tests: slopes against differences, steps against the rules in double precision, checkpoint | pass |

**Speed: no cost, 3.6% faster** (in turns, 600 batches each: 729,870, 726,017 and 727,012 positions a second without; 757,139, 754,310 and 747,361 with). Half-precision rows and no catching up of missed steps save more than the group rows cost.

## The matched short run

256 columns, 100 million positions of our own games and two Leela months, the same order, seed and start for all; wide pawn pairs (`short.sh`, `judge.sh short`). V = val-g13 and val-g19 together.

| | Gain on V |
|---|---|
| CPU, the recipe that had gained (`net-pairs-0101`) over the old one | +0.54% [+0.36, +0.71] |
| CPU, this branch over the old one | +0.48 [+0.29, +0.66] |
| **card, this branch over the old one** | **+0.41 [+0.22, +0.59]** |
| card against CPU, old recipe | +0.05 [-0.04, +0.14] |
| card against CPU, this branch | -0.02 [-0.12, +0.08] |

**The card brings the gain.** One seed. The ranges hold no training noise; equal recipes differ by up to 0.06 here. The two full-width nets `pairs-s1` and `pairs-s2` (other seeds and data orders) differ by 0.03 [-0.08, +0.16].

## The arm (bars fixed before it starts)

`relsh-s2`: 1,024 columns, 6.83 billion positions, wide pawn pairs, `--rel-shared --rel-ridge 100000`; seed, data, order, rates and start of `pairs-s2`, which is the control (val-g13 0.018060). Only the switch differs.
About 2 h 45 min of our card.

**Loss first.** V = val-g13 and val-g19 together, each net at its best scale, 95% by blocks (`judge.sh relsh-s2`).

| Gain on V | Then |
|---|---|
| **0.20% or more**, lower end above 0 | 4,000 games at 100,000 nodes, both nets on one engine commit (`games.sh`) |
| 0.05 to 0.20%, or the lower end below 0 | no games; second seed against `pairs-s1`, when the card has room |
| under 0.05% | stays out of the next full net; closed at this size if the upper end is under 0.20% |
| val-g13 more than 2% worse at the end of an epoch | stopped |

**Why 0.20%.** 1% of loss has been worth 6 Elo (small nets against games) to 22 (pawn pairs, first seed). So 0.2% is 1 to 4 Elo. Below that no affordable match says anything.

| 4,000 games (+-6 Elo) | Then |
|---|---|
| 0 or more | part of the next full net's recipe |
| -4 to 0 | second seed |
| below -4 | closed |

The games can show harm, not a gain of 2 Elo. The rows cost the engine nothing, so "no harm and a better loss" is enough; the proof is the full net's own match.

**Do rare relations profit?** (`rel-rare`) Held-out positions are sorted by how often training has shown their rarest relation. Yes, if the class under a million sightings gains more than its number of men alone would give,
with the lower end of its range above that. If instead the gain sits in the common classes, the reason is another one, and more data need not wear it away.
This explains a result; it decides nothing. Tried on `pairs-s1` against `pairs-s2`, where nothing should show: no class stands out. In the arm's training 0.4% of all relation occurrences belong to relations seen under 100,000 times,
4.4% to those under a million; but 46% of positions hold one of the latter.

**Forecast.** At 256 columns +0.45 and +0.61%. Gains shrank three to four times from 256 to 1,024 columns: **+0.15%, 80% between -0.05 and +0.35**. At least 0.20%: 35%. In Elo +1 to +2.
In the full net, with ten times the data, perhaps +0.1%: rare relations are then seen more often. About +1 Elo, 80% between -1 and +4. These are guesses.

## How to start (after the review)

On the desktop, `~/agent-runs/rel-shared`; `DRY=1 bash run.sh relsh-s2` checks everything that needs no card.

    ~/agent-runs/gpu-search/turn.sh rel-shared-arm now bash ~/agent-runs/rel-shared/run.sh relsh-s2 > ~/agent-runs/rel-shared/run.out 2>&1

Then `bash judge.sh relsh-s2`, and if the bar is passed `bash games.sh relsh-s2 7854fa37049d1befb04bbbef403fd01c2a46f831`. A scale of the scores more than 2% off goes to the coordinator before any game.

**Settled before the start (coordinator, 2 Jan, 13:20 UTC, from the review):** where two bars fit, "under 0.05%" wins over "lower end below 0". The arm judges the package: shared rows, hold-back and a step size per row.
