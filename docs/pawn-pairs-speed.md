# Pawn pairs, cheaper (1 January 2027)

Branch `pawn-speed-0101`, on `pawn-pairs-1231`. Question: today's form (`docs/pawn-pairs.md`) costs +8.2 to +8.7% time a node on AVX2, about 9 Elo at 1.1 a percent, of the +16 [+5, +27] that its net led by
at 100,000 nodes after 1,186 of 4,000 games. What gives the same for less?

## Ideas, written down before reading what had been tried

| Idea | Same net? | Then |
|---|---|---|
| E1 the parent's sums where the pawns are the same | yes | that is the table's last entry already: no line saved |
| E2 a small set of structures in front of the table | yes | tried before (64 to 4,096 entries within 1.5%) |
| E3 sums as bytes | no | sums of the trained net reach 900, and 14% are beyond a byte. In units of 8 they fit, and the rows can be rounded: +0.000024 loss of the 0.000135 gained. Half the lines of sums, all of the rows: 1.5% at most. Needs training with that rounding to be free |
| E4 one pass for relations and pairs, common prefetch | yes | each line is read once already; what is left is waiting for the rows of a new structure. Tried: requested before the relations are found, added after (`Cache::request`, `Cache::sums`). **No gain, see below** |
| E5 requests when the move is made | yes | tried before |
| R1 pairs straight into the head's first layer, whole sums kept: 1 line a hit | no | **built: `--pawns-direct`** |
| R2 the same with the kings' halves in the key | no | part of R1: 2 x 906 rows |
| R3 fewer columns | no | **built: `--pair-cols 64` or `128`** of the 256 of each half (32 is impossible: some kernels take 128 lanes at once) |
| R4 rows of low rank | no | a sum of low rank still has to become 512 lanes; same lines read |
| R5 a small net of its own on the pawns, its output kept | no | costs as R1, trainer needs new kernels; only if R1 shows value |

## What the trained net says

`pairs-s1`, val-g13 (709,695 positions). Without its pair rows 0.020590, as trained 0.018050 (control 0.018185).

| Change to the trained rows | Loss | |
|---|---|---|
| units of 2, 4, 8, 16 | 0.018055, 0.018065, 0.018074, 0.018167 | rows of 5 bits would nearly do |
| only the first factor of each product, only the second | 0.018963, 0.018860 | both are used (not trained for it) |

Columns are used evenly: the strongest half holds 65% of the squared weights. So no column can be dropped without training.

## Small nets trained around each form

128 columns, `kb8m`, relations on 64, 42 million positions of `pool8` twice, one seed, loss on val-g13. A narrow net knows less by itself, so the gains are larger than at full width; only their ratios are used.

| Form | Loss | Gain | Of today's form |
|---|---|---|---|
| control | 0.022616 | | |
| today's: all free columns | 0.022266 | 0.000350 | 100% |
| half of them: one factor of each product | 0.022342 | 0.000274 | 78% |
| **R1: straight into the first layer** | 0.022541 | 0.000075 | **21%** |

On `plumstead`, its own control, the same data in another order (98 million positions less the usual skips), one seed:

| Form | Loss | Gain | Of today's form |
|---|---|---|---|
| control | 0.022407 | | |
| today's: all free columns | 0.021992 | 0.000415 | 100% |
| **a quarter of them (`--pair-cols`; 64 of 256 at full width)** | 0.022111 | 0.000296 | **71%** |

R1 keeps a fifth: what pawns say is worth most multiplied with where the pieces are, and only columns of the accumulators do that. Trained on frozen accumulators of the 1/10 control, no form gained anything (41
million positions), as with the pawn facts of 22 December: not usable.

## Time a node

`plumstead` (AVX2, Broadwell, four cores, nothing else running, but a noisy neighbourhood: the quartiles are 5 points apart, main against a copy of itself +0.6%). Rows of zeros, same tree, user time, median of the
rounds' ratios to main and, in brackets, of the least times.

| Form | depth 13, 20 rounds | depth 12, 40 | depth 16, 11 | last version, depth 13, 32 |
|---|---|---|---|---|
| today's (0e5a0fd4) | +9.0 (+9.9) | +6.8 (+6.5) | +7.9 (+11.0) | +7.6 (+8.4) |
| the same sums, rows requested early | +10.1 (+9.4) | +7.8 (+8.8) | +10.2 (+11.5) | |
| and places worked out instead of looked up | | +8.6 (+8.8) | +11.0 (+12.2) | |
| and keys in a huge page | | | | +9.4 (+7.1) |
| half of the columns (128) | +6.3 (+5.7) | +4.5 (+6.1) | +8.3 (+7.3) | +5.6 (+6.1) |
| **a quarter (64)** | +5.5 (+6.3) | +3.6 (+4.3) | +6.6 (+5.8) | **+3.3 (+3.8)** |
| direct | +3.9 (+4.9) | +2.4 (+4.1) | +4.1 (+4.1) | **+1.5 (+2.2)** |

- **No exact version is faster than today's.** Four changes that keep every value were tried; all are within the noise or about a point slower. Keep 0e5a0fd4 for the trained net.
- **Parts switched off** (40 rounds, depth 12): adding the sums costs nothing (+0.3% direct, +0.9% for 64 columns); finding them costs all of it (+4.2 and +3.9%). The direct form's tables moved into huge pages in the
  last version, and its figure fell from about 4 to about 2%: on a virtual server small tables read at random are dear. The wide form pays for its lines.
- With 32 columns the bench differed by one node, and by 20,000 with the lookup switched off: 128-lane kernels read past the sums. That size is refused now.
- AVX-512 is not measured.

## What it comes to

At 76 Elo a doubling (1.1 a percent), from the +16.1 [+10.2, +21.9] of today's form (4,004 games at 100,000 nodes) and the shares above. The shares are of loss, in small nets, from one seed, so each of these may be off by 4.

| Form | Gain at equal nodes | Time | Left |
|---|---|---|---|
| today's | +16.1 | 8% = 8.8 | +7.3 |
| a quarter of the columns | about +11.4 | 3.5% = 3.9 | about +7.5 |
| direct | about +3.4 | 2% = 2.2 | about +1 |

**A quarter of the columns is the best form that needs training, and it is level with today's, not better.** An arm is worth its 3 card-hours if the timed match of today's form ends near zero, or before a full-size net, where
the other 192 columns could take another input. Odds that it beats today's form on the clock by 2 Elo or more: about 30% (a guess).

## To train the arm

The recipe and order of `pairs-s1` plus `--pawn-pairs near --pair-cols 64`, with `NNUE_CUDA_REL=f,a` as there (required). Trainer built on the desktop from fb8be81f (`~/agent-runs/pawn-speed/tgt`); pull and build the head first.
Then `net_pack.py net.bin joined.bin --hidden 1024 --kb 64 --pair-cols 64` and `make EVALFILE=`. Columns beyond 64 start at zero and get no gradient; `net_pack.py` refuses a net in which they are not empty.

Not checked yet: the CUDA change has been built but never run on the card (repeat `check.sh` with the switch: switch off byte for byte, host check, CPU against card; `--pawns-direct` together with relations likewise), and the
engine's tests with random rows ran on NEON only. On AVX2 only the benches with zero rows were compared (109426).
