# Attack inputs for less time (1 January 2027)

Branch `attack-cheap-0101`. Measuring engine and scripts: `attack-cheap-measure-0101` (`relsplit`, `research/attack-cheap/`), never to be merged. 1% of time is about 1.1 Elo at fast time controls.

## Answer

1. **Saved, with identical evaluations: 1.1 to 1.4% of the time per node on AVX2 servers** (Broadwell, three builds). Nothing on ARM; AVX-512 code is unchanged. New rows are now requested in three steps instead of all at once.
2. **The relations take 37% of the time per node on AVX2, and 14 points of that are waiting for rows.** No other exact change we tried helps.
3. **The next real step is smaller rows.** With 4 bits a value instead of 8, the search takes 4.7% less time a node on AVX2 in game positions, but only 1.3 to 1.5% on Zen 5. Rounding today's rows that far costs about what halving the columns cost, so it needs training with the rounding. **Put aside on 1 January** (section 5).

## 1. Where the time goes

One program, parts switched off in random order. Every variant searches the same tree: each evaluation returns the value recorded in a first, normal search. 13 bench positions, depth 13, 1.04 million nodes, 0.56 evaluations a node. Broadwell: 24 rounds, two identical variants differed by 0.2 ± 1.0.
The desktop shared its cores with games, so its figures are rough. Points of the whole search time, 95%.

| Step | AVX2, Broadwell | AVX-512, Zen 5 |
|---|---|---|
| Waiting for rows (caches and pages) | 13.6 ± 0.8 | 8.4 ± 2.4 |
| Adding them, once near | 6.9 ± 0.5 | 5.8 ± 3.6 |
| Row numbers, lists | 5.1 ± 0.6 | 6.4 ± 3.2 |
| Loading and storing the sums | 4.8 ± 0.7 | 1.5 ± 2.3 |
| New attack sets, which relations changed | 4.6 ± 0.5 | 4.9 ± 4.5 |
| Comparing boards, choosing the start, bookkeeping | 3.6 ± 0.5 (the saving of `known_maps` is taken off) | 4.6 ± 4.0 |
| **All** | **37.3 ± 0.5** | **30.4 ± 2.3** |

The 512 columns read at the activation are not in it. This agrees with a split made the night before, which the brief did not know of: 39%, 11 of it waiting, with 4.9 for those columns (`docs/cheap-net-2026-12-30.md` on `cheap-trainer-1230`, section 5).

Counts (bench positions, depth 12, 333,000 updates):

- 18.6 rows an update for both sides, 149 cache lines: 10.2 out, 8.4 in. Positions from whole games have fewer (6.8 a side, same page).
- It starts from the position below in 63% of updates, from the last one on the same ply in 29%, from further below in 8%.
- Sides rebuilt because a king crossed the middle: 1.3%, with 16 rows each. Updates for a position not itself evaluated: 4.6%, on purpose (97dd16a0).
- **A few thousand rows carry most of the traffic:** 1,024 rows 60%, 4,096 rows 87%, 8,192 rows 95%.
- 94% of the rows taken out were among the last 256 rows used (128 KB), 51% of those added. 16% of all uses go beyond the last 512 rows; a third of these are to rows outside the top 4,096.

## 2. Ideas, written down before the old attempts were read

Bars, fixed then. Exact: at least 1% on AVX2, range above 0, in two builds. Changes to the net: proposed for training only if held-out positions keep 90% of the relations' gain and the saving is worth twice the loss.

| Idea | Exact | Guess | Odds | What came of it |
|---|---|---|---|---|
| Fetch fewer lines ahead, or later | yes | 0.5% | 20% | **-1.1 to -1.4%, kept** |
| One loop for all rows of a side | yes | 1-2% | 35% | not built: one more operation a row on a loop that is at the limit of its three vector ports |
| Cheaper split of a row's two bytes | yes | 0.5-1.5% | 35% | not built: every form needs as many port slots, or loses the top bits |
| Row numbers without a walk from attacker to attacker | yes | 1-2% | 40% | built twice: +1.0 ± 0.8, +1.3 ± 0.9, slower |
| Rows in order of use | yes | 0 | 5% | not built: a row is 8 whole lines, and far-apart pages cost only 2 to 10 ns a load |
| Start from the position with fewest rows | yes | 0.5-1% | 25% | skipping the comparison with the last one on the ply: -0.2 ± 1.0, nothing |
| Sums straight into the activation, not stored | yes | 1% | 25% | closed the night before: the most it could give was -0.2 ± 1.2 |
| Less copied for each ply | yes | 1% | 35% | not tried: copying the sets is part of the 4.6 points above |
| No sums for positions whose value is not needed | yes | 0-1% | 15% | they are worked out only on demand already |
| **Rows of 4 bits** | no | 2-5% | 35% | -7.3% on bench positions, **-4.7% in game positions, 1.3 to 1.5% on Zen 5**; put aside, section 5 |
| Drop kinds of relations | no | 2-6% | 40% | dear for what it saves; section 4 |
| 256 columns | no | 5-7% | 30% | closed 30 December: -7 Elo in long games |
| Rows as a sum of two smaller ones | no | 0 | 10% | not tried: twice as many rows to add |
| One fact for "attacked by a pawn", and the like | no | 5-10% | 15% | not tried; masks recover 3% of the step (`bet-destinations-1231`) |

## 3. The change

All eight lines of every new row used to be requested while the relations were numbered: about 66 lines an evaluation, where a Broadwell core can wait for ten at once. Now the numbering requests the three lines of the first walk over the rows, and each walk requests those of the next.

Only with the 256-bit kernels on CPUs not made by AMD, the rule the net already uses for such things (`fewer_lines`): on Zen 5 with its 256-bit kernels the same steps cost 1.9 ± 0.6%.

60 positions from whole games (17.5 pieces on average), 30,000 nodes each, all engines in turn, identical play checked at every search; a copy of main as the null.

| Machine and build | Null | This branch |
|---|---|---|
| Broadwell, AVX2, normal build | +0.08 ± 0.12 | **-1.40 ± 0.11%** |
| the same, branch targets aligned to 32 bytes | +0.06 ± 0.22 | **-1.12 ± 0.16%** |
| the same, functions aligned to 64 bytes | -0.08 ± 0.12 | **-1.14 ± 0.16%** |
| Zen 5, 256-bit kernels (steps off) | -0.13 ± 0.33 | -0.16 ± 0.36% |
| Zen 5, AVX-512, normal build | +0.01 ± 0.24 | +0.52 ± 0.31% |
| the same, branch targets aligned | +0.45 ± 0.38 | +0.56 ± 0.46% |
| the same, functions aligned | -0.03 ± 0.31 | -0.17 ± 0.24% |

AVX-512 runs the same instructions as before (the count differs by 0.01%), so its +0.5% in the normal build should be where the linker puts the code, not the change; one of the other two builds shows nothing, the other no more than its null. It is a cost in that build all the same, if a small one. The ranges cover noise within one build; between builds there is about 0.3 more.

Other forms, in one to three builds of the measuring engine: half of each row at first and the rest after all numbers, -0.6, -1.2 and -0.6; three lines, then all five others in the first walk, -0.5 and -1.8; no request for the second half, +0.2 ± 0.5; no requests at all, +2.9 ± 0.8; all through the second-level cache only, +1.9 ± 0.9; rows taken out first, +0.2 ± 0.8.

Checks: bench 134095; `evalhash` equal on Broadwell (187,146 evaluations); `cargo test rel::` with AVX2 and AVX-512 (7 of 7 each), all tests on ARM; perfttest, selftest 200. Not run: Intel CPUs after Broadwell, AMD before Zen 5.

## 4. What needs training

Losses of the shipped net on the trainer, rows changed and nothing else. As shipped: val-g19 0.018481, val-g13 0.017958.

**Smaller steps in the rows:**

| Rows | val-g19 | val-g13 |
|---|---|---|
| multiples of 2, 4, 8 | +0.000007, +0.000015, +0.000028 | +0.000002, +0.000014, +0.000036 |
| multiples of 16, from -128 to 112: 4 bits | +0.000149 | +0.000126 |
| the same, a step of its own for each column | +0.000149 | +0.000115 |
| **4 bits, rounded so that the sums of 400,000 real views come out right, not each row** | **+0.000114** | **+0.000103** |
| 4 bits only for rows outside the 4,096 used most | +0.000034 | +0.000026 |
| only the 16,384 rows used most, the others zero | +0.000878 | +0.000803 |

- **Time, measured** with 4-bit rows of zeros against 8-bit rows of zeros on the same tree: **-7.3 ± 0.8% on Broadwell, -6.6 ± 3.6% with AVX-512 on Zen 5.** Both kernels match the definition on random rows. Half the lines, and twice as many rows in each cache. ARM has no kernel yet.
- **Loss, for scale:** 256 columns against 512 lost 0.000110 and 0.000087 (30 December) and then 0.7 Elo in short games, 7 in long ones, speed included. So rounding alone is no better than that closed route.
- **Against the bar:** 90% kept is not clear. 0.000114 is about 6% of the relations' step if that is the 8.8% of `bet-destinations-1231`, but 21% of what the shipped net gained on its predecessor, which was wider. I propose it because training with the rounding usually wins back most of such a loss; that is a guess here.

**Kinds left out** (val-g13, one kind zeroed at a time, no training after). Queens guarding pawns are 10.5% of the traffic, at a loss of 0.000511; knights guarding pawns 6.6%, 0.000134. Seven kinds cost little for their traffic: knight guards queen or rook, knight attacks knight, and queens guarded by pawn, bishop or rook, queen guards rook.
Together 10% of the traffic and, added up, 0.00009 of loss. By the split that is about 2.4% of time, less the cost of choosing. `--rel-lean`, which leaves out much the same, measured -2.6 ± 0.9%.

### Proposals

As first written; the odds of the first one are withdrawn (section 5).

1. **Rows of 4 bits, trained with the rounding** (`--rel-step 16`, as `--ft-step 4` does for the piece rows). Needs the switch in the CUDA trainer, a loader, and a kernel for ARM; then one fine-tune of the shipped net, about an hour or two of card time.
   First gate, free: val-g19 and val-g13 each within 0.00004 of the shipped net. Then games at 100,000 nodes, then on the clock. Expected +8 from time, -2 to -4 from loss. ~~Odds of +3 or more on the clock: 45%.~~ Withdrawn: that allowed neither for game positions nor for Zen. It also halves the table, 19 MB less in the binary.
2. **The seven cheap kinds dropped**, only as a switch in a net trained anyway. Expected +1 to +2. **Odds of a measurable gain: 15%.** Not worth a run of its own.

## 5. Rows of 4 bits: the saving in game positions, the bar, and why it stops here

60 positions from whole games, 60,000 nodes each, replayed on the same tree, rows of zeros, against the stepped fetch of section 3 where it is on:

| | Saving | Elo at 1.1 a percent |
|---|---|---|
| Broadwell, AVX2 (20 rounds) | **4.7 ± 0.2%** | +5 |
| Zen 5, AVX-512 (30 rounds) | **1.3 ± 0.7%** | +1.5 |
| Zen 5, 256-bit kernels (30 rounds) | **1.5 ± 1.2%** | +1.5 |
| ARM | not measured | |

**The bar, fixed before any training.** The excess of loss is counted against a control trained the same way without the rounding, on val-g19 and val-g13 (shipped net: 0.018481 and 0.017958). 0.000001 of loss is taken as 0.075 to 0.12 Elo at equal nodes, from 256 against 512 columns and from the pawn pairs.

- PASS: at most 0.000020 on each set and 0.000012 on their mean, which Zen's saving still covers. CLOSED: a mean above 0.000030. Between: a gain on our servers only.
- Time, with the real net and final kernels, in game positions: at least 4% on Broadwell, and the lower end above 0 on Zen 5.

Rounding without training costs 0.000109 on the mean, so training would have to win back nine tenths. Odds (guesses): PASS 10%, between 25%, closed 65%; +3 Elo on Zen about 5%. The rating lists and GitHub's machines mostly run Zen. **Not trained, and no loader or final kernels built** (coordinator, 1 January). Nothing here shows that the training would fail.

**Take it up again** when a net changes clearly more rows an evaluation (pawn pairs and through-blocker rows together, for example), or for a test machine where waiting for rows dominates.

## Limits

- The adaptive rounding was fitted on val-g12, apart from both test sets, all our own games. T80 positions were not tested.
- The order by use comes from 13 bench positions; the 4,096 and 16,384 rows of section 4 from val-g12.
