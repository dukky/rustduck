# Pairs of pawns as inputs: design, costs, and the bar (31 Dec 2026)

Branch `pawn-pairs-1231`. Engine, CPU trainer and CUDA trainer know them; off unless `--pawn-pairs` is given or the embedded net has the rows.
**Nothing is trained, nothing is merged or queued, and the CUDA part has not run on a card.**

## The inputs

One feature per pair of pawns, of either colour, on the same file or on neighbouring files. Two sets, for the arm the first:

| Set | Pairs | Which |
|---|---|---|
| `near` | **906** | pairs that can still matter to each other. One colour: on one file, or at most two ranks apart on neighbouring files. Two colours: not yet past each other (each ahead of the other) |
| `files` | 1,488 | all pairs on the same or neighbouring files |

- **Why these.** Chains, phalanxes, support, doubled and blocked pawns are single pairs; "isolated" and "passed" are the absence of pairs in `near`, which a sum of rows
  can say. Files further apart say nothing in these terms. Pawns that have passed each other can neither stop nor take each other.
- **Seen from each side:** its own first rank at the bottom, mirrored with its king, own and enemy instead of white and black. No other dependence on the king: a change of king bucket
  costs nothing, crossing the middle of the board means other rows. A pair counts for both sides or for neither.
- **Factoriser:** none for these rows. It exists to share what the 64 king blocks have in common, and these rows have no blocks.
- **Order of the rows:** a pawn is a number, its square less 8 for an own pawn, 48 more for an enemy one; pairs (a, b), a < b, in ascending order.
- **Columns: the 512 that relations do not feed** (the second and the fourth quarter of the 1,024). The usual choice elsewhere is all columns. It was built first, in the accumulators, and
  timed: +17%, against +11% for half of them. The free half has no inputs yet that relate pieces to each other, and it has room in 16 bits, which the relations' half has not (30,674 of 32,767).
  What it costs in strength is unknown; for the relations 256 columns kept 82% of what 512 gained in loss.
- Bytes with the relations' limit (`--rel-clip 127`), behind the relation rows in the same file: 38.4 -> 38.9 MB.

This differs from the `nets-pawn-inputs` branch (22 Dec, parked): that one fed named facts (passed, isolated, ...) into the first small layer.

## How often (measured)

| | pairs `near` | relations |
|---|---|---|
| active per side, training positions (16,384 of val-g13) | 11.7 (`files` 12.2) | 19.5 |
| active, positions evaluated in `bench 13` | 20.5 | |
| per evaluation and side in `bench`: rows changed against the accumulator below, `files` | 3.1 (42% of updates change the pawns) | 9.3 (30 Dec) |

Pawn structures are less repetitive than hoped: with a table of 256 entries a side 18% of the look-ups are new, with 1,024 14%, with 4,096 10%; a new one takes 8.6 rows.

## Engine

`src/rel/pairs.rs`. The pairs' sums are kept apart from the accumulators, like the relations', and added on the way to the activation (`rel::Adds`). A table keyed by the pawns and the
side's mirroring holds 1,024 sums a side; a new structure starts from the last one used, and the pairs that went and came are subtracted and added with the relations' vector code. A build whose
embedded net has no pairs has none of this (`pairs::ON`), and refuses such a net in `EvalFile` with a message.

**Time per node**, rows of zeros, so the same tree (1,188,953 nodes at depth 13), interleaved in random order, one core:

| | AVX2 (server `canada`, alone, 20 rounds) | AVX-512 (desktop, under load, 14 rounds, wide spread) |
|---|---|---|
| this branch with main's net, against main | +1.2% (quartiles 0.0 to +2.2) | an earlier form -0.5% (-4.0 to +2.1) |
| **with `near`, against this branch with main's net** | **+7.8%** (+7.1 to +8.9) | **about +8%** (+1.6 to +17) |
| the same against main | +9.2% (+8.0 to +10.1) | |
| `files`, 256 entries a side, an earlier form | +10.0% (+8.7 to +11.5) | |

The +1.2% without pairs is near the noise, but a merge to main would need a speed test of its own.

**The aim of 2% is missed by far.** Tried: sums inside the accumulators (all columns +17 to +18%, half +11%), sums in a table (+8.6%), the table in a huge page and its entries requested early
(+7.9%), starting from the most similar of four entries, and one choice of part per kernel step (no gain, taken out again). Fewer rows hardly help. In a profile (desktop, AVX2 kernels) about two thirds of the
extra time is new structures, the rest look-ups and the additions. At 76 Elo a doubling, 8% is **about -8 Elo**. Left to try after a pass: 256 columns (about half of it, a guess).

## The arm and the bar (fixed before any training)

One 1/10-scale net, `pairs-s1`: recipe, data, order and seed of the control `ctl-s1` (`~/agent-runs/xray/run/ctl-s1`, val-g13 0.018185) plus `--pawn-pairs near`. 4,000 games at 100k fixed nodes
against the control. Losses decide nothing, except the usual stop (val-g13 more than 2% above the control's at an epoch end).

The time a node that the rows cost, measured with the engine as it is when the games end, counts as 1.1 Elo a percent (76 a doubling).

| Result of the 4,000 games, less the cost in time | Then |
|---|---|
| **+4 or more** (so about +12 or more at 8%, +7 or more at 3%), and the lower end of the games above +2 | 4,000 games at 10+0.1, which decide; for more than an arm, the lower end above 0 |
| 0 to +4 | a second seed, with its control |
| below 0, or the games themselves below +4 | closed at this size |

(Changed on 31 December after the review and before any training: the first bar, +8 whatever the cost, only broke even at 8%. The coordinator set this one.)

**My expectation (a guess):** +5 at 100k nodes, 80% between -2 and +13. At least +8: about 30%. At least +12: 12%. A gain on the clock without faster code: 15%. Reasons for little: a relation already
says which pawn defends or attacks which, and 1,024 columns know every pawn's square; the small nets of 22 Dec gained 78% of what the first threat rows did, but the frozen shipped net nothing.
Reason for more: pairs side by side, on one file and "no enemy ahead" are in no input today.

**Cost.** Card: about 3 to 3.5 h plus some 15 min of checks (control 2.4 h; 31 rows a side instead of 19.5). Servers: under 1 h at 100k nodes.

## How to start

On the desktop, `~/agent-runs/pawn-pairs`: `build.sh COMMIT` (done, pins every input in `inputs.sha`), `DRY=1 bash run.sh pairs-s1` (passes), then

    ~/agent-runs/gpu-search/turn.sh pawn-pairs now bash run.sh pairs-s1 > run.out 2>&1

It checks the pins, the data, the control's net and 25 GB free on `/`, then `check.sh` on the card: without the switch byte for byte the trainer that made the control (60 steps, both kernel paths); forward and backward against
the host; the fast path, both backward kernels and forced catch-ups give the same bytes; the pairs get weights; and the CPU trainer agrees. The net comes out as `run/pairs-s1/joined.bin`, for `make EVALFILE=`
(not `EvalFile` of a build without pairs).

## Further arms

| Arm | Needs |
|---|---|
| all 1,488 pairs: `run.sh files-s1` | nothing: a line in `arms.txt`. Almost the same rows are active (12.2 against 11.7), so little is expected |
| pawn pairs on all columns | the trainer and engine code of 55a0aa9, which had them; +17% time |
| relations on all 1,024 columns (`--rel-width 1024`) | trainer: nothing; engine: `rel::COLS` 1,024 (two asserts, `Extra::at`, the walks of `sum256`) and `net_pack.py`'s widths. About twice the rows' memory and adding time: relations cost about half of a node's time today |
| first small layer 32 wide | trainers built with `--features h1-32`; engine: `H1 = 32`, its kernels exist; another start, as `warm1024` is 16 wide: `~/agent-runs/h1024/Am1.bin` is, but was made for the older head with a linear output. So also a control from that start. Hint: `h1024-rel512c` (32 wide, older head, that start) has val-g13 0.018087 against `ctl-s1`'s 0.018185 |

## Tests

- **Numbers of the rows:** three definitions written apart agree: engine, trainer, and `scripts/diag/pawn-pairs/fixture.py` (both sets, 8 positions, both sides), plus the engine's test, which lists pairs a fourth way.
- **Engine:** the table's sums equal the definition through random games with en passant, promotions, castling, kings that cross the middle and moves taken back; evaluations equal those of a fresh state.
  Kernels with random sums on both halves equal the scalar code. All on AVX-512; on AVX2 on `canada`.
- **Trainer:** gradients against finite differences (20 of the pairs' own), batch against reference bit by bit, both sets, with the limit.
- **Engine against trainer** (`scripts/diag/pawn-pairs/agree.py`), 2,000 positions, random rows: mean 0.25 cp, most 0.50, as with rows of zeros; the rows move the value by 95 cp on average.
- **Bench:** 109426 with main's net and with rows of zeros embedded; 137575 with random rows, embedded and through `EvalFile`, and in the first engine, which kept the sums in the accumulators.
- **Embedding:** the build takes both row counts, and `embedded_sums_fit_their_lanes` counts the pairs in their own columns: at most 10,224 of 32,767 with rows of zeros, 17,619
  with random rows of up to 127 (the relations' columns 30,674 as before).

## For the reviewer

- `Adds` holds raw pointers: `sums` gives two entries that must stay as they are during one evaluation (one table a side, so the second look-up cannot replace the first's entry).
- `Pairs::replace` with source and destination the same entry.
- CUDA: `cut` and `part`, the top bit of a segment's length, list capacity 128 a side on average with pairs (asserted).
- `docs/peer-analysis-2026-11-19.md` in this repository states another family's number of rows and how it comes about. I saw that line in a search; the sets, columns and order here are my own, from the brief's hint "files at most one apart".
