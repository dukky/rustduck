# Facts of pieces: king zone, mobility, loose pieces (an arm at 1/10 scale, 1 January 2027)

392 more inputs beside pawn pairs on 64 columns and the facts of files (`docs/pairs-files.md`). What they are: `src/rel/men.rs`. Why they are tried, all small nets, counts and the floor of their cost: `docs/cheap-inputs-2027-01-01.md` on `cheap-inputs-0101`.
In nets of 256 columns, one seed, they took 2.03% (own held-out set) and 2.20% (val-g13) off the loss of `pf`'s shape; pawn pairs take 1.26% at that width.

## The arm

`pieces-s2`: `pf-s2`'s recipe word for word (data, order, seed 2, steps, rates), plus `king,mob,loose` in `--hot`. **Control: `pf-s2`**, val-g13 0.018757, 0.018376, 0.018159, 0.018098 by epoch. One change, so loss and games read cleanly.
Folder `~/agent-runs/piece-facts` on the desktop; its scripts are `research/piece-facts/run/` here. Engine and trainers: this branch.

## GO, before the card is touched

Set by the coordinator, in the small nets at 256 columns: **the shuffled twin of the three stays near zero, and the second seed keeps more than half of the first one's gain on both sets.** Read as: twin at most a fifth of the arm's gain on each set (0.4); seed 2 at least 1.02 on H and 1.10 on V. Otherwise no start.

## Checks on the card (`check.sh`, in the same turn; no training unless all hold)

1. Facts of pieces off: byte for byte the trainer that made `pf-s2`, with `pf-s2`'s switches, both kernel paths.
2. Forward and backward against the host, both paths, with the new rows.
3. Plain and fast kernels, the other backward kernel, forced catch-ups: the same bytes. **Two runs of the fast path: the same bytes.**
4. Exported rows (`mask.py`): pairs zero beyond column 64 of each half, facts zero within the first 64, **rows of facts that cannot happen zero** (a knight that reaches 9 squares), and at least 70% of the 258 that can happen with weights.
5. The exported net in the engine (AVX-512 and AVX2) against the trainer, 2,000 positions; the joined file as `net_pack.py` makes it.
6. Card against CPU trainer after 24 steps at a high rate: all rows, and pairs, files, pieces by themselves; **and among the values that are not zero, at least 90% of the same sign** (the review of `pairs-files` found the old figure weak, as most values there are zero).
7. Speed, with and without.

## Bars (fixed 19:09 UTC, before the twin, the second seed or anything of this arm was seen)

**Loss** only flags: the usual stop, more than 2% above the control at an epoch's end. Expected on val-g13 at the end: 0.01785 to 0.01795 (0.8 to 1.4% lower; half of the small nets' gain is a guess, as wide nets know part of it: pawn pairs took 0.53 to 0.74% here against 1.26% there).

**Games:** 4,000 at 100,000 nodes against `pf-s2`, in the same source and the same build shape (`pf-s2` padded with 392 rows of zeros, `pad.py`).

| Result | Then |
|---|---|
| **+10 or more**, lower end above +4 | the speed work (rows of differences, shared unions, no second pass over the sums), then 10+0.1; a candidate for the full-size net |
| +4 to +10 | a second seed with the speed work going on beside it; both seeds together must be worth more than the measured time after that work, at 1.1 Elo a percent |
| below +4 | the three do not pay at full width even at the floor of their time (4 to 4.5%, about 5 Elo): into the drawer, with the small nets' result beside them |

Time is no condition for the arm or for its first games (owner's rule). Expected: +12 (80% between +3 and +22).

## Result of the training (2 January, 02:53 UTC)

| Epoch | `pieces-s2` | `pf-s2` | lower by |
|---|---|---|---|
| 1 | 0.018615 | 0.018757 | 0.76% |
| 2 | 0.018281 | 0.018376 | 0.52% |
| 3 | 0.018088 | 0.018159 | 0.39% |
| **4** | **0.018017** | **0.018098** | **0.45%** |

- **Below what I expected** (0.8 to 1.4%; 2.1% in small nets): a net of full width and 68 times the training knows most of these facts by itself. For comparison, same seed and recipe: pawn pairs on all free columns 0.018060 (0.53% below the net without any of this, 0.018157), file facts beside narrow pairs 0.018098. All of it together is 0.77% below.
- Pawn pairs' 0.53 to 0.74% were worth +16.1 at 100,000 nodes; at that rate 0.45% is about +11, in the middle of the bars. The games decide.
- After training: engine against trainer 2,000 positions, mean 0.25 centipawns, most 0.50, AVX-512 and AVX2. 16-bit bound 12,517 (relations' columns) and 10,778 (free ones) of 32,767. All rows fit a byte. 213 minutes.

## The games

| | |
|---|---|
| source, both sides | `piece-facts-0101` at 38cd84ab |
| arm | `run/pieces-s2/joined.bin`, sha256 546606be…f0c6, bench **142122** |
| control | `nets/pf-s2-pad.bin` (`pf-s2` with 392 rows of zeros), sha256 b0f03444…6080, bench **139645**, the same as `pf-s2` in its own engine |
| first match | 4,000 games, 100,000 nodes, Threads 1, Hash 256, UHO_Lichess_4852_v1 |

No timed match with this engine: its first form costs +34.5% on AVX2.

## Games of the full form (2 January, OpenBench 256)

`pieces-s2` against `pf-s2` at 100,000 nodes: **+4.5 [-1.3, +10.3]**, 4,000 games. The middle band: a second seed, if the price allows one.

## The price of the narrow form (2 January, 05:46 UTC): about 10%

Branch `piece-narrow-0102` (7a4c4b0c). 32 columns of each half instead of 192, nothing kept from ply to ply, all facts added afresh from a table with one entry for each piece and ten more, both sides in one entry, the sets attacked shared with the move ordering. Exact against the trainer with random rows (20,000 positions, ARM and AVX2) and against a definition by walking; same tree with rows of zeros.
`plumstead`, AVX2, 56 positions of our own games, 30,000 nodes, 16 rounds, percent of time over the same engine without the facts:

| Form | run 1 | run 2 |
|---|---|---|
| a copy of the base | +0.1 ± 0.5 | +0.8 ± 0.7 |
| first form, all free columns | +35.3 ± 1.3 | |
| second: narrow, added afresh, entries of words | +11.5 ± 0.6 | +9.1 ± 0.9 |
| third: mobility in bytes, one empty entry (half the added misses by counters) | | +11.2 ± 0.9 |
| **fourth: loose pieces in three entries a side** | | **+10.4 ± 0.6** |
| the fourth without sharing the attacked sets | | +9.6 ± 1.0 |

One form reads 9.1 and 11.5 in two runs, so **the forms are not told apart: 9 to 11.5%.** The third and fourth brought nothing that can be measured, nor did the sharing.

**Where it goes** (fourth form, parts left out in turn, errors about 0.8): copying the pawns' block 1.4; mobility and the sets attacked about 0.3; facts of kings about 3.2; loose pieces about 0; **adding the entries about 5**. In run 1 the facts split the other way round (mobility 3.3, kings 0), so only their sum is safe: **3 to 4% for working out the facts, 5 to 6% for adding them, 1% for the block.**

**Floor.** Measured: with the adding left out entirely, 4.5 to 5.0% remain. Reckoned: 4%, if the facts took half as long and all entries always lay in the first-level cache. My two earlier reckonings were five and two times too low, so the measured figure is the one to use.

## What it would take

Worth of the narrow form at equal nodes: **about +5 ± 3** (the games' +4.5 and the loss together, 88% kept by narrowing, a seed's noise of 2). At 1.1 Elo a percent:

| Time | needs | chance that the narrow form is worth it |
|---|---|---|
| 10%, today | +11 | 2% |
| 7% | +7.7 | 16% |
| 5%, the adding free | +5.5 | 40% |
| 4%, reckoned floor | +4.4 | 55% |

Reaching 5% is itself unlikely after three rounds (I say one in five). **All in all about one in ten that these three end as a gain on the clock, and then a small one, 1 to 3 Elo.** Three things could change that: a full-size net that gets twice as much from them; AVX-512, not measured; facts defined anew so that few change with a move (today 98% of the evaluations see other mobility).

## The card arm in the narrow form: ready, not started, not recommended now

`~/agent-runs/piece-narrow`, built and pinned at 7a4c4b0c: 205 engine tests on AVX-512 and AVX2, dry run and the checks without a card passed. Arms `narrow-s2`, `narrow-s1`.
**Second control?** `narrow-s2` against `pf-s2` needs none, but it is the same seed again: it tells whether narrowing keeps the gain, not whether the gain is real. An independent second seed is `narrow-s1`, and it needs its own control `pf-s1` (3.2 h more): a net of one seed against a control of another carries the seeds' difference, about 4 Elo, as large as what is to be measured.
