# What goes beside the pawn pairs in the next full-size net (1 January 2027)

Engine and trainers: `pairs-files-0101` 96468494 (on `pairs-xray-0101`). **Nothing is trained, merged or queued.**

The day's first plan was pawn pairs on 64 of the 256 free columns of each half together with the inputs through one blocker. As coded today those cost more time than they win, so they are not in tonight's nets
(their times and ideas: the last section of `docs/xray-inputs.md`). Tonight's arms, 1/10 scale, seed 2, beside `ctl-s2` and `pairs-s2` (pawn pairs on all 256 free columns), which exist:

- **`pf-s2`**: pawn pairs on 64 columns, and on the other 192 the **facts of files** (`docs/cheap-inputs-2027-01-01.md`: on each file passed, isolated, doubled, no pawn, for both sides, and a blocked pair).
- **`p64-s2`**: pawn pairs on 64 columns alone. Without it `pf-s2` would differ from `pairs-s2` in two things at once.

## Time a node

Server with AVX2 (Broadwell), worker stopped. 60 positions from whole games, 30,000 nodes each, all engines in turn, rows of zeros, so all play alike (checked at every search). Two builds with the code laid out differently. Percent of main's time, ± 95% within a run.

| | run 1, build A | run 1, build B | run 2, build A | run 2, build B |
|---|---|---|---|---|
| a copy of main | -0.6 ± 0.4 | 0.0 ± 0.3 | +0.1 ± 0.4 | -0.4 ± 0.4 |
| **pairs on 64 columns** | +3.7 ± 0.5 | +4.0 ± 0.2 | +4.4 ± 0.3 | +3.6 ± 0.4 |
| pairs on 256 | +7.8 ± 0.6 | +7.3 ± 0.2 | +7.9 ± 0.3 | +6.8 ± 0.4 |
| **pairs on 64 and facts of files** | | | +7.3 ± 0.3 | +7.1 ± 0.4 |
| triples through a blocker alone | +11.9 ± 0.6 | +11.9 ± 0.3 | | |
| pairs on 64 and triples | +14.9 ± 0.6 | +15.4 ± 0.4 | +15.5 ± 0.3 | +15.3 ± 0.4 |
| the same, triples on 64 columns | +13.0 ± 0.5 | +13.7 ± 0.3 | | |

- **Facts of files bring the net to the price of wide pairs,** not to 3% over narrow ones: the sums of 512 lanes have to be read at each evaluation, as for wide pairs. They still need no pass and no list of their own.
- The cheap-inputs study measured +5.9% [+4.3, +7.1] for narrow pairs, in the bench positions at depth 12. I trust the figures above more for play: positions from whole games change fewer rows than the bench's, four figures here agree within 0.8, and the spread is far smaller.
- **In the bench everything is dearer** (depth 13, least times of 6 rounds on two cores, noisy; medians in brackets): narrow pairs +3.5% (+7.8), wide +6.9 (+7.6), narrow with facts +8.4 (+11.1), narrow with triples +23 (+24.5). So the choice of positions matters, most of all for the triples; the clock decides.

## The facts of files in the engine

All nine depend on the pawns alone. So their rows (72, of 512 bytes, zero on the pairs' columns) go into the sums that the pawn pairs' table keeps for each pawn structure (`src/rel/pairs.rs`), and are touched only when a structure is new.
A structure without pawns has rows as well ("no pawn here"), so unused entries of the table are marked.

**File of rows:** relations, triples, pairs, facts, each but the first optional; the number of rows tells which. Header byte 5: the pairs' width in units of 32 columns (0 all, 2, 4), 8 more if the facts stand behind the pairs (not set: on the relations'
columns), plus 16 times the triples' width. `pf-s2`: 76,018 rows, byte 10; `p64-s2`: 75,946 rows, byte 2. A build refuses a file of another shape. Old nets load as before.

**16 bits:** the free columns reach at most 11,195 of 32,767 with the shipped net and random rows up to 60. `run.sh` tests the bound again with each trained net (`run/*/bound.txt`).

## Start

On the desktop, in `~/agent-runs/pairs-files`:

    DRY=1 bash run.sh pf-s2 p64-s2      # needs no card; passes
    ~/agent-runs/gpu-search/turn.sh pairs-files now bash run.sh pf-s2 p64-s2 > run.out 2>&1

**Card:** about 3.2 and 3 hours, checks included (estimates: control 143 minutes, `pairs-s2` 169, some 10 minutes of checks an arm).

`run.sh` checks the sums of its inputs, 25 GB free and the control, then `check.sh` on the card with the arm's own switches, and trains only if all of this holds:

1. Switches off: byte for byte the trainer that made the control, both kernel paths.
2. Forward and backward against the host. This does not see which columns a step leaves out.
3. Two forward and two backward kernels, and forced catch-ups: the same bytes.
4. **The column mask, in the exported rows,** of a net after 400 steps and of two after 24 steps at a high rate, by the card and by the CPU: pairs exactly zero beyond column 64 of each half, facts exactly zero within the first 64, and all kinds of rows with weights.
5. The exported net in this engine (AVX-512 and AVX2) against the trainer: 2,000 positions, at most 0.55 cp. The joined file is byte for byte what `net_pack.py` makes.
6. CPU trainer against card: all rows, the pairs' by themselves, the facts' by themselves. Weak for the pairs (review): 75% of their values are always zero, so even swapped halves would pass, with 0.8125 within one unit against a limit of 0.8.
   Checks 2, 4 and 5 stand beside it; a later run should gate on the values that are not zero.

`check.sh` deletes each net when it is done with it, `net-*.e1.bin` too.

## Comparisons and bars (fixed before any training)

**Loss only flags** (changed after the review, before any result: the first bars, down to 0.000015, were finer than the noise; wide pairs gained 0.000135 with one seed and 0.000097 with the other).
Both nets play their 4,000 games at 100,000 nodes whatever their loss, unless one ends above the control `ctl-s2`. Read on val-g13 after the last epoch; val-g19 by hand afterwards as a second reading, without a bar.

| Question | Compared | Expected on val-g13 (control 0.018157, `pairs-s2` 0.018060) |
|---|---|---|
| What do the files bring? | `pf-s2` with `p64-s2` | 0.00003 to 0.00008 lower |
| What does narrowing cost at full width? | `p64-s2` with `pairs-s2` | keeps 65 to 90% of the gain: 0.01807 to 0.01809 |
| Is the combination as good as wide pairs? | `pf-s2` with `pairs-s2` | 0.01804, ± 0.00003 |

The usual stop holds: more than 2% above the control at an epoch's end.

**Games,** in this order, all nets in the same engine source, 4,000 games each:

1. At 100,000 nodes: `pf-s2` against `pairs-s2`, then `p64-s2` against `pairs-s2`. Files against none at equal width is the difference of the two (± 8).
2. Each result is set against time at 1.1 Elo a percent: **score = result + 1.1 x (time of wide pairs less the arm's)**, fixed from the table above at +0.5 for `pf-s2` and +4 for `p64-s2`. A score below -4 closes the arm.
3. **The arm with the better score** plays `pairs-s2` at 10+0.1.

| At 10+0.1 against `pairs-s2` | The full-size net gets |
|---|---|
| above +1 | that arm's inputs |
| +1 or less, or both arms closed | pawn pairs on all 256 free columns |

**So if an arm only equals wide pairs, wide pairs go in:** trained twice, +16.1 [+10.2, +21.9] at 100,000 nodes, and at 10+0.1 +5.3 [-0.3, +10.9] and +7.2 [+1.6, +12.8] against their controls. Nothing new is needed for them.

**What these matches can tell.** 4,000 games know a difference to about 6 Elo either way. An arm that is truly 2 better comes out above +1 in about two cases of three, one that is truly 2 worse in about one of seven. The candidates cost the card about the same, so that is enough to choose; it is no proof of a gain.

**My expectation (a guess):** `pf-s2` +2 at equal nodes and +2 on the clock; `p64-s2` -4 and 0. That either truly beats wide pairs on the clock by 1 or more: 50%.

## Submitting the games

1. On the desktop, `grep DONE run.log`, and read `run/ARM/agree.txt` and `bound.txt` ("no lane can go beyond N of 32767"; if N is larger, no games before that is settled).
2. Nets: `~/agent-runs/pairs-files/run/pf-s2/joined.bin`, `.../p64-s2/joined.bin` and `~/agent-runs/pawn-pairs/run/pairs-s2/joined.bin`. They are in the form the engine takes; `net_pack.py` is not needed (made from `net.bin` it wants `--pair-cols 64`, and for `pf-s2` also `--files-side right`).
   Upload each to OpenBench as a network for Rustduck. `pairs-s2` is there as `1231-pawn-pairs-s2`; compare its checksum.
3. Source, both sides: `pairs-files-0101` at 96468494. The width of the rows is fixed by the net a binary is built with, so each side is built with its own net (the worker does that, `make EVALFILE=`); never load one of these nets by the option `EvalFile` into another's build.
4. Bench numbers: for each net, in a clean clone at that commit, `make EVALFILE=/path/joined.bin EXE=/tmp/x && echo bench | /tmp/x | tail -1`. They differ by net, and `pairs-s2` needs a new one: its 132815 belongs to an older source.
5. Options as in tests 232 to 234: `Threads=1 Hash=256` on both sides, book `UHO_Lichess_4852_v1.epd`, 4,000 games; for matches 1 and 2 `N=100000`, for the last `10.0+0.10`.

## Checked so far

- Engine: the table's sums equal a definition by looking at every square, in random games with moves taken back, kings that cross the middle and positions without pawns, random rows of both kinds; NEON, AVX-512 (Zen 5), AVX2 path. All 205 tests pass in a build for this shape.
  An independent test by the cheap-inputs agent against the trainer passed too (`scripts/diag/pawn-pairs/agree_files.py`).
- Trainer: gradients against finite differences and batch against reference in these forms.
- For each arm a net of the CPU trainer after 24 steps, exported and joined: engine against trainer mean 0.25 cp, most 0.50, on AVX-512 and AVX2; masks exact; 835 of 906 pair rows and 72 of 72 fact rows with weights.
- main's net: bench 134095, as main; rows of zeros too.
- **Not run on a card:** the CUDA trainer is built; narrow pairs and facts of files have never been on one.

## Doubts

- The combination's lead over wide pairs is 0.1 to 0.24% of loss in 512-column nets, one seed. Small nets flatter such facts.
- The shuffled twin, which shows how much of a gain is only room for more weights, was run at 256 columns only.
- Times are for AVX2 on one kind of server; AVX-512 and ARM are not measured.
- The shipped net's relation columns stand close to the 16-bit bound (30,674). Neither input adds to them, but a new full-size net may land elsewhere; the test says so at the build.
