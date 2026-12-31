# Pawn pairs, cheaper (1 January 2027)

Branch `pawn-speed-0101`, on `pawn-pairs-1231`. Question: today's form (`docs/pawn-pairs.md`) costs +8.2 to +8.7% time a node on AVX2, about 9 Elo at 1.1 a percent, of the +16 [+5, +27] that its net led by
at 100,000 nodes after 1,186 of 4,000 games. What gives the same for less?

## Ideas, written down before reading what had been tried

| Idea | Same net? | Then |
|---|---|---|
| E1 the parent's sums where the pawns are the same | yes | that is the table's last entry already: no line saved |
| E2 a small set of structures in front of the table | yes | tried before (64 to 4,096 entries within 1.5%) |
| E3 sums as bytes | no | sums of the trained net reach 900, and 14% are beyond a byte. In units of 8 they fit, and the rows can be rounded: +0.000024 loss of the 0.000135 gained. Half the lines of sums, all of the rows: 1.5% at most. Needs training with that rounding to be free |
| E4 one pass for relations and pairs, common prefetch | yes | each line is read once already; what is left is **waiting for the rows of a new structure: they are now requested before the relations are found and added after** (`Cache::request`, `Cache::sums`) |
| E5 requests when the move is made | yes | tried before |
| R1 pairs straight into the head's first layer, whole sums kept: 1 line a hit | no | **built: `--pawns-direct`** |
| R2 the same with the kings' halves in the key | no | part of R1: 2 x 906 rows |
| R3 fewer columns | no | **built: `--pair-cols 32, 64 or 128`** of the 256 of each half |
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

R1 keeps a fifth: what pawns say is worth most multiplied with where the pieces are, and only columns of the accumulators do that. Trained on frozen accumulators of the 1/10 control, no form gained anything (41
million positions), as with the pawn facts of 22 December: not usable.
