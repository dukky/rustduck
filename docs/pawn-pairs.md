# Pairs of pawns as inputs: design, costs, and the bar (31 Dec 2026)

Branch `pawn-pairs-1231`. Engine, CPU trainer and CUDA trainer know them; off unless `--pawn-pairs` is given or the embedded net has the rows.
**Nothing is merged or queued.** The CUDA part passed its checks on the card on 31 December (18:34 UTC), and the arm `pairs-s1` has been training since.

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

Pawn structures are less repetitive than hoped: 53% of evaluations see other pawns than the last one, and with a table of 256 structures 18% see new ones, with 1,024 13%, with 4,096 10%. A new one is
8.2 rows a side away from the last one used, 5.9 from the best of 16.

## Engine

`src/rel/pairs.rs`. The pairs' sums are kept apart from the accumulators, like the relations', and added on the way to the activation (`rel::Adds`). A table keyed by the pawns and the
two sides' mirroring holds 4,096 structures, both sides' sums in one entry, the keys apart from the sums. A new structure starts from the most similar of the 16 used last; the pairs that went and
came are found once for both sides, and their rows subtracted and added with the relations' vector code. A build whose embedded net has no pairs has none of this (`pairs::ON`), and refuses such
a net in `EvalFile` with a message.

**Time per node**, rows of zeros, so the same tree (1,188,953 nodes at depth 13), interleaved in random order, one core, against this branch with main's net (which is level with main: -0.2% [-1.9, +0.9]):

| | AVX2 (server `canada`, alone, 16 to 20 rounds) | AVX-512 (Zen 5 desktop under load, 40 rounds, wide spread) |
|---|---|---|
| **pairs `near`, today's form** (two runs) | **+8.2%** (+7.6 to +9.2) and **+8.7%** (+8.0 to +10.3) | **+5.8%** (+0.7 to +10.6) |
| the first table (one entry a side, 1,024 a side) | +9.7% (+8.8 to +11.3) | +6.6% (+3.8 to +11.0) |
| pairs inside the accumulators, only the changed ones applied | +13.8% (+12.7 to +15.3) | +10.6% (+3.8 to +14.5) |
| today's form, only 256 of the 512 columns touched | +5.8% (+5.2 to +7.7) | +6.2% (+2.8 to +10.6) |

`nuremberg` was playing timed games when its loan ended, so AVX-512 on a server is not measured. The desktop's numbers only say that the order is the same and the cost perhaps a little lower.

### Where it goes (31 Dec, evening)

Parts switched off one at a time, on `canada` (first table): the additions alone +2.8%, plus finding and loading sums +5.2%, plus new structures +9.5%. Cycles counted in today's form, of about 10,000
per evaluation, search included: 0.55 times per evaluation the pawns are not those of the last one, and loading that structure's sums costs 200; 0.11 times it is a new one, for 1,800 cycles each, 200 in all,
of which only a third is adding rows; the additions and slower neighbours take about 100, and the rest is what the search loses from its caches.

**It is memory traffic, not arithmetic.** A changed structure means 32 cache lines of sums, a new one about 100 lines of rows, and a line from the shared cache costs some 11 cycles there. Things that
changed the arithmetic or the misses without changing the lines hardly moved the time:

| Tried | Result |
|---|---|
| 45% fewer extra instructions (the kernels choose their part once a step; pairs found once for both sides) and 44% fewer rows (best start of 16; four times the entries) | +9.0% instead of +9.5% |
| tables of 64, 256, 1,024 and 4,096 structures; sums requested early, not at all, or past the L2 cache | all within 1.5% of each other |
| **pairs in the accumulators**, so that a node whose pawns stay pays nothing | nothing to pay is right (+1.5% with no pairs applied), but every change then means some 94 lines of rows for both sides instead of 32 of ready sums: finding and requesting alone +10.1%, +13.8% in all |
| refreshes from the table | not built: 0.23 refreshes per evaluation could at best save part of what the form above loses |
| structures split into halves of the board (counted only) | 0.17 instead of 0.24 new ones at equal memory, but twice the additions |

**The aim of 2 to 3% is out of reach with 512 columns on such a server.** Even 256 columns cost +5.8%. All 1,024 columns would double the lines: +17% when it was built first, and no
cheaper way was found. At 76 Elo a doubling, 8% is **about -8 Elo**.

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

- `Adds` holds raw pointers: `Cache::sums` gives two sums that must stay as they are during one evaluation. Only another call changes the table.
- `Pairs::replace` with source and destination the same entry; `Adds::step` points before the sums of the pairs, so that all lanes of a step use one offset.
- CUDA: `cut` and `part`, the top bit of a segment's length, list capacity 128 a side on average with pairs (asserted).

## Provenance

The set of pairs, their order, the columns and the engine code are our own, designed from the general idea (public: nets with inputs for pairs of pawns) and the hint "for instance files at most one apart"
in the task. No other engine's code, paper or forum post was opened for it. Two things about another family were seen: `docs/peer-analysis-2026-11-19.md` in this repository, found by a search, gives a
row count of 4,560 and the product it comes from, and the task and the owner's size survey mention "about 4,500" rows. That is all pairs of 96 pawn squares; ours are 906 (or 1,488) chosen by what the
pawns can still do to each other, and numbered in our own order.

## On today's main (branch `pawn-pairs-engine-0102`, 2 January 2027)

The engine of this page at 0e5a0fd4, for the full net: 906 pairs on the 256 columns of each half that relations leave free. Nothing else of the later branches (narrow pairs, facts of files, triples). `docs/pawn-pairs-speed.md` on `pawn-speed-0101` found no faster exact form.

One change against that engine: main's new rows of relations are requested in steps on some CPUs; the pairs keep their own request.

| Check | Result |
|---|---|
| main's own net: bench, evaluation hash | 134095, as main (ARM) |
| `pairs-s2`, engine against trainer, 2,000 positions of random games | mean 0.26 centipawns, most 0.50: rounding |
| the same net: bench 129162 and one evaluation hash | ARM, AVX2 (Broadwell), AVX-512 and AVX2 on Zen 5 |
| a stand-in on the 8-bit grid (`pairs-s2` with its piece rows rounded), before rounding, 6,000 positions walked by updates | mean 0.0001, most 0.0015 centipawns |
| all unit tests, perft, selftest 200 | ARM, AVX-512, AVX2, x86-64-v2 and no flags |
| an engine without pairs, given a net with them | says so and keeps its own net; so never test through `EvalFile` |

**Time a node against main** (Broadwell, worker off, 60 game positions, two arrangements of the code, one search tree; an identical copy -0.1 and -0.3 ± 0.3):

| | A | B |
|---|---|---|
| this branch with main's net, no pairs | +0.8 ± 0.2% | +0.5 ± 0.3% |
| with main's net and pair rows of zeros | +6.5 ± 0.2% | +6.7 ± 0.3% |

The pair rows are memory of their own (zeros are stored as 0x80 and 0 bytes, all written), so the caches see them. Real rows were not timed: they change the tree. On AVX-512 and ARM nothing was timed here.

**From the finished net to a match:** `scripts/land-pairs-net.sh NET NAME` checks the files and the disk, measures the scale of the scores against the other side's net, has the trainer evaluate 8,000 positions, packs, embeds, tests, benches and commits, and prints both commits and benches. 3 to 6 minutes, some 4 more with the neuron order fitted (the default). It pushes only with `PUSH=1`. The exit code says whether it worked.
Planted faults were caught: wrong checksum, wrong file, no trainer, rows beyond a byte, a trainer that evaluates another net, scores 10% too large.

**Scale of the scores** (`scripts/net_scale.py`): the ratio of the root mean squares on 40,000 positions each of val-g19 and T80 March, where the mean of both nets' scores is under 400. `pairs-s2` against main's net: 1.006. A straight-line fit reads 0.93 there, and 1.09 the other way round, because two nets differ by some 50 centipawns on such positions; a factor fitted in one direction would call nets of equal scale 7% apart.
More than 2% off, the script stops. `RESCALE=1` then sets `SCALE` in `src/nnue.rs`, the one number the whole output is multiplied by: the last layer and the skip scaled together, without rounding. Done in the weights, the skip's steps of 1/64 moved scores by 25 centipawns (rms, factor 1.03).

Not covered: `scripts/netref.py` and `net/desc` know no pawn pairs, so the third implementation does not check this net. A position with 48 pawns, which no game has, crashes a build with pairs.
