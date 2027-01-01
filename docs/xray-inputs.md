# Inputs through one blocker (x-rays): design, costs, and the bar (30 Dec 2026)

Branch `xray-inputs-1230`. Engine and trainer support exist, off unless the net's file has the rows. **Nothing is
trained, nothing is merged or queued.** Reviewed 30 Dec at 332ac4d1: the feature code is right; three things around it
were not, see "After the review".

## The inputs

One feature per triple (S, B, T): S a bishop, rook or queen, B the first piece on one of its rays, T the next piece
behind B. Pins, skewers, discovered attacks and batteries are all such triples. Kings count as B and as T (unlike in the
relation inputs, where a king is never a victim), or absolute pins would be missing.

A row is: S's colour and kind (6), B's (12), T's (12), B's square (64) = **55,296 rows**, colours and squares seen from
each perspective, mirrored with its king. They follow the 75,040 relation rows and add to the same 512 columns, with the
same byte limit (`--rel-clip 127`): 130,336 rows in all, the rows' table in memory 38 -> 67 MB.

The blocker's square, not the target's: the blocker is the piece that is pinned, or that can move and open the line. S's
square is left out (for relations, dropping the attacker's square lost nothing in the small-net test of 26 Dec). Both
choices are guesses that only an arm could test.

## How often (measured)

`scripts/diag/xray/games.py` on 400 of our own ladder games at 120+1 (24 Dec, book moves skipped): 48,880 positions,
per perspective.

| | active | changed per game move |
|---|---|---|
| today's relations | 20.6 | 5.56 |
| triples (the encoding above) | 5.7 (median 3, 99% at most 19, most 22) | 2.02 |

By pattern, per position: own piece behind own piece 2.76; own in front, enemy behind (discovered attack) 1.81; enemy
behind enemy not worth more 0.47; pin or skewer of something worth more than the blocker 0.36; defence through an enemy
0.18; absolute pin 0.15.

In the search (`bench 13`, 720,000 evaluations, temporary counters, from the last evaluated position): 10.5 triples in
the position, 4.5 rows changed per perspective (2.4 out, 2.1 in) against 9.3 for relations, 3.2 of 7.6 sliders affected.
Bench positions are busier than whole games.

## Engine cost (measured on an M3 laptop, NEON, scalar finding)

Same binary and same net order, rows of zeros for the triples against none, so evaluations and tree are identical
(1,188,953 nodes at depth 13); 10 rounds, arms interleaved in random order.

| | time per node |
|---|---|
| this branch with the embedded net (switch off) against main | +0.3%, noise; bench 109426 on both |
| triples on | **+19.4%** (quartiles +18.5 to +19.6) |

Of that about half is finding the triples and half adding their rows (+9.6% with finding only, +21% in all, in the first
version, which looked up all sliders; keeping each slider's reach, `Seen::ext`, then saved 1.6 to 3%). At 76 Elo per
doubling +19% is about -19 Elo.

**What vectors would do (not built, not measured; x86 tests ran under Rosetta, AVX-512 only compiles):**
- AVX-512: the relation kernel already computes slider sets eight at a time; the reach without first blockers is one
  more such pass in it, and the new squares are a mask. Making row numbers from the lists is the same work as for
  relations.
- AVX2 and NEON: four and two sliders at a time, less gain. The row additions already use the vector kernels of the
  relation rows on all three; what is left there is memory traffic.
- A guess, not a measurement: 8 to 12% after that work, so -9 to -13 Elo. Dropping the "own behind own" class (48% of
  the triples) would be the next cut, at an unknown price in strength.

## Evidence before a full run, and the bar (fixed now, before any training)

One 1/10-scale arm: the decided design (1,024 columns, 512 with relations, limited) plus `--xray`, against the existing
1/10 net of that design, same data, order, seed and command. 4,000 games at 100k fixed nodes. Losses decide nothing,
except the usual stop (val-g13 more than 2% above the control's at an epoch end).

| Result | Then |
|---|---|
| at least **+15**, lower end above +9 | write the fast kernels; then only timed games decide (10+0.1, then 60+0.6, lower end above 0), before any full run |
| +8 to +15 | a second seed with its control; go on only if the two together give at least +12 |
| below +8 | closed at this size |

The bar is that high because the fixed-node gain must first pay the 9 to 19 Elo of time above. For comparison, `wide`
gave +23.8 at 100k nodes and +10.3 on the clock after its speed work. My expectation, a guess, is that this arm does not
reach +15: most of what a triple says can be worked out from pieces and relations the net already sees.

**Cost.** Card: about 4.5 to 5 h on the 1080 Ti for the arm (estimated from 3.5 h for the 512-column relation arm and
about 4 h for the present design at 1/10; the triples add list entries), 9 to 10 h more if a second seed and control are
needed. CPU trainer speed with `--xray` was not measured. Servers (estimates for our eight): 4,000 games at 100k nodes
under 1 h; if it passes, 4,000 at 10+0.1 about 1 h and at 60+0.6 about 6 h.

## After the review (30 Dec, before any training)

- **Control.** `h1024-rel512c` has the older output head (`pairwise`, first layer 32), which this engine cannot load. So
  the arm and a new control are both trained in the shipped head (`pairwise-skip`, first layer 16, from the warm start
  of the shipped net), same data, order and seed. One more net, about 2.6 h of card. The bar above is unchanged.
- **CUDA.** `rel_catchup` was launched with one grid row per waiting relation row; a grid holds 65,535 and with `--xray`
  about 100,000 wait (52,600 to 54,500 without), so the fast path (`NNUE_CUDA_REL=f,a`) would have stopped with an
  error. It is now launched in pieces. Not yet run on a card.
- **Embedding.** The build accepts both row counts. Rows of zeros embedded: bench 109426; random rows of +-9: 128895
  embedded and through `EvalFile`.
- **16 bits.** `embedded_sums_fit_their_lanes` now counts the triples, one a ray at most. Embedded net 30,674 of 32,767
  as before; with random rows of +-9 32,258; of +-127 52,945, so it fails as it should. A trained net may fail this
  bound without ever overflowing in play: then the bound has to be made tighter, or the rows' limit lower, before use.

## What is built

- Engine: `src/rel/xray.rs` (finding and the definition by walking), a few lines in `src/rel.rs`. A rows file with
  130,336 rows switches it on; the embedded net has 75,040, so it is off.
- Trainer: `--xray` (needs `--rel full`), in `tools/nnue-trainer/src/rel.rs`. The batch trainer and the CUDA kernels
  take lists of row numbers, so the kernels need no change (one launch did, see above). The trainer under `tools/` here is `threat-teacher-1229`'s,
  copied unchanged in its own commit (main has no relation trainer).
- `scripts/net_pack.py` accepts both row counts.

## Tests

- Engine: updates and walks through real moves equal the definition by walking, with and without the rows (NEON, and
  the AVX2 path under Rosetta).
- Both: `scripts/diag/xray/fixture.txt` (rows of 10 positions, from a third implementation in Python) checked by the
  engine's and the trainer's tests.
- Trainer: gradients against finite differences and batch against reference with `--xray`.
- End to end: `scripts/diag/xray/agree.py`, 2,000 game positions, random rows for the triples (nothing trained): engine
  against trainer mean 0.25 cp, most 0.50, the same as without them; the added rows move the value by 38 cp on average.
- main's gates: perfttest 8/8, selftest 100, `cargo test` all pass, bench 109426 unchanged.

## Before any training, and for the reviewer

- **Not done:** the CUDA trainer was not compiled with this (no nvcc here). Run its `NNUE_CUDA_REL_CHECK` with `--xray`
  on the card, and the check that with `--xray` off the net is byte for byte the control's, before the arm.
- Not tested on real AVX-512 hardware; the x86 tests under Rosetta run the AVX2 path only.
- Review: the 16-bit bound of the accumulator with up to some 22 more rows of +-127 per perspective; the list capacity
  (`2 * LIST`, asserted); the unsafe writes in `xray::diff`; `rel::MAX` went 128 -> 192 in the trainer, and the CUDA
  buffers assume an average of at most 64 entries a perspective (about 26 expected).

## Times on AVX2, a second form, and where the time goes (1 January 2027, branch `pairs-xray-0101`)

Broadwell server, worker stopped, 60 positions from whole games, 30,000 nodes each, rows of zeros, identical play checked. This judges today's code, not the idea: the work on its speed goes on in `xray-speed-0101`.

**In all:** triples alone +11.9% time a node against main (two builds, ± 0.3 and 0.6). Beside pawn pairs on 64 columns +15 in all, of which the triples 11 to 12. With the triples on 64 of the relations' 256 columns of each half 1.7 to 1.8 less.
In the bench (depth 13) the two together cost about +23%, as its positions change more sliders. At 1.1 Elo a percent, +9.2 at equal nodes pays for 8.4%.

**The split,** beside narrow pairs, one build, 56 passes, parts left out while the tree stays the same (an identical copy +0.3 ± 0.5):

| Part | Points |
|---|---|
| Which sliders saw a changed square, their reach without first blockers, targets that went and came; also 512 bytes more kept for each position | 4.8 ± 0.5 |
| The square in between and the numbers of the rows | 2.0 |
| Requesting, waiting for and adding the rows | 4.4 |
| **All** | **11.2 ± 0.4** |

**What was tried here** (the first form is the one of 30 December, a slider at a time with a branch each):

| Step | Result |
|---|---|
| The 64 kept sets copied and tested with the vector code of the attack sets; only sliders that saw a change looked at | nothing visible on ARM, not timed alone on AVX2 |
| No branch on what changed: targets collected, then one loop over all of them | the same |
| The square in between worked out, not looked up in 32 KB | 0.0 and -0.6 points in two builds: at most half a point |
| Rows on 64 columns, in a table of 7 MB instead of 28 and with a pass of their own | -1.7 to -1.8 points; what that costs in strength is unknown |

**Ideas, none built.** My guess at a floor is 5 to 7 points, so at best 2 to 4 Elo left; a guess from the split, not a measurement.

1. **One slider pass for both inputs.** The relations already work out the new attack set of each slider touched. Its reach without the first blockers needs the same lines with other blockers: two in one vector pass, or eight sliders at a time with AVX-512 as in `fast::find`. Aims at the 4.8.
2. **Not keeping the reach.** 512 bytes are copied for each position. The old reach can be worked out again for the three or so sliders touched, if "saw a changed square" can be told without it: the attack sets and a line test on the changed squares. Trades copying for two vector passes; unclear.
3. **Rows that are near.** The rows are spread thinner than the relations' over 55,296. Count how the traffic is spread: if a few thousand carry most of it, train only those (the others zero and skipped while numbering), which saves waiting and adding together.
4. **Fewer triples.** Own piece behind own piece is 48% of them. Dropping it takes off about half of all three parts. First a free check with the trained `xray-s1`: those rows set to zero, loss on val-g13 and val-g19.
5. **Only triples with worth:** target worth more than the blocker, or a king, or an own slider behind (batteries). The same free check says which classes carry the gain.
6. **Rows of 4 bits** (`docs/attack-inputs-cheaper-2027-01-01.md`) would halve the lines here too; needs training with the rounding.

4 and 5 change the net and so need an arm; but their check costs only minutes and says more about the floor than any faster code.

Patches for the split and all raw times: `~/pairs-xray` on the server used (`f0.patch`, `f1.patch`, `meas*.out`, `g-*`, `h-*`, `k-*.json`).
