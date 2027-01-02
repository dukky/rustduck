# Cheap inputs for the net (1 January 2027)

Question (owner): which inputs give the net useful information it lacks and cost only a few nanoseconds a node on 64-bit, AVX2 or AVX-512?
Cost comes first: the list starts from what a node holds or can get without a missed cache line.

## 1. First list, written before reading the other branches

Places where a number can enter: **S** = the first small layer (16 sums, past the wide accumulator; a row is 16 bytes), **H** = choice of the head, **A** = rows of the accumulator (16 or more lines each), **K** = a value kept under a key.
Path = the value would depend on how the position was reached, which spoils the hash table and the evaluation cache.

| # | Candidate | Enters | What the net does not see today | Path |
|---|---|---|---|---|
| 1 | Count matrix: squares in (attack set of side and kind) AND (zone), 12 sets by 8 to 16 zones | S | attacks on EMPTY squares: the relations only name attacked pieces | no |
| 2 | Mobility alone: squares reached by kind, without own pieces and squares covered by enemy pawns (part of 1) | S | as 1 | no |
| 3 | Attacks on the squares round each king, by kind (part of 1) | S | as 1 | no |
| 4 | Safe checking squares by kind | S | needs a line from the king crossed with attack sets | no |
| 5 | Kings' open lines: queen reach from the king among pawns only | S | occupancy along lines | no |
| 6 | Pinned pieces, and own pieces that would discover a check | S | relations stop at the first piece | no |
| 7 | Loose pieces: attacked and not covered, attacked by a lesser piece, by kind | S | the AND of several relations | no |
| 8 | Passed pawns by rank, stop square free, covered, attacked | S | "no enemy pawn on three files" is an AND over up to 15 squares | no |
| 9 | Pawn counts: blocked, doubled, isolated, backward, levers, islands | S | as 8 | no |
| 10 | Space, and holes no enemy pawn can ever cover | S | as 8 | no |
| 11 | Bishops: same or opposite colours, pawns on the bishop's colour | S or H | parity of squares summed over pieces | no |
| 12 | Castling rights, as 4 bits | S | **not in the net at all** | no (in the key) |
| 13 | Castling rights in rows of the own king that no block can use | A, no new memory | as 12 | no |
| 14 | En passant possible | S | not in the net at all | no (in the key) |
| 15 | Fifty-move count | S | not in the net; scaled afterwards | **yes** |
| 16 | State of each file (passed pawn, open, half open) in pawn rows of ranks 1 and 8, which are never used | A, no new memory | as 8 | no |
| 17 | Square control: union of attacks by side and kind, 768 bits, on 16 to 64 columns | S or own small sums | as 1, with the squares kept | no |
| 18 | Attack count of every square as a board of bytes, straight into the first small layer | S | as 1 | no |
| 19 | Attacks on empty squares as relations, 32 columns | A, few columns | as 1, by square pair | no |
| 20 | Head by queens on or off, times piece count | H | nothing new, a product it must build itself | no |
| 21 | Head by kings on the same or opposite wings | H | each side's king is known only to its own block choice | no |
| 22 | Head by blocked centre or number of pawns | H | as 8 | no |
| 23 | Only the small float layers chosen by a second key; the 16 KB of first weights stay shared | H | as 20 to 22 | no |
| 24 | Pawn skeleton hashed to 4,096 rows of 16 bytes | S | whole skeletons | no |
| 25 | **Small net on the pawns alone, kept under the pawn key**; its 16 to 64 outputs go to S | K | everything of third order and above among pawns | no |
| 26 | The same on pawns and both kings | K | shelter, races | no |
| 27 | The pawn vector scales the 16 sums instead of adding to them | K | structure decides what matters | no |
| 28 | Material key: 16 bytes by exact counts | K | imbalances, which are not linear | no |
| 29 | File patterns: own and enemy pawns of one file, 729 states by 4 files, 16 bytes each | S | as 8 | no |
| 30 | Shelter patterns: own and enemy pawns round the king by PEXT | S | as 8 | no |
| 31 | Static evaluation of parent and grandparent | S | trend | **yes** |
| 32 | Correction history's value | S | what the search learned | **yes** |
| 33 | Last move's square and kind | S | tension just made | **yes** |
| 34 | Products of our columns with theirs, beside products within one side | S | no new input; a relation between both sides' views | no |
| 35 | Learned masks over 8 boards at once with VPTERNLOG and VPOPCNTQ | S | as 1 | no |
| 36 | Best capture by exchange value | S | sequences on a square | no |

## 2. What the other branches already say (read after the list)

- **Where an input enters matters more than what it says.** Pawn pairs straight into the small layer (S) kept 21% of what the same pairs gain on columns (`pawn-speed-0101`, one seed): facts are worth most multiplied with where the pieces are.
- Counts of attackers, king ring and mobility (`wide`) added nothing on top of the relations in 256-column nets (0.025628 against 0.025605 to 0.025753, one seed). So 1 to 3 start with low odds **in form S**. On columns they were never tried.
- Named pawn facts into S (`nets-pawn-inputs`, 22 December): 78% of the gain of the first threat rows, on nets WITHOUT relations; cost 1.5% (AVX2) to 2.7%; parked.
- Output heads by material on top of material bands: rejected. Castling and en passant inputs: dead on diagnostics (22 December). Our training records hold neither, so 12 to 14 cannot be trained with today's data at all.
- Learned masks (35, and 1 in its general form) belong to `bet-destinations-1231`; lines through a blocker (4 to 6) to `xray-inputs-1230`; states of pieces (7) to `piece-states-1231`. Not repeated here.

**The design that follows: hot rows (form M).** A few hundred rows at most, without king blocks, added to sums that are loaded at every evaluation anyway: the relations' 512 columns. 100 rows of 512 bytes are 50 KB and stay in L2; with 64 columns 300 rows are 20 KB. Nothing is loaded for a fact that did not change, and no new array of sums is read or written.
Limit: 16-bit room. Today's bound on the relation columns is 30,674 of 32,767, so such rows need a tighter limit than 127, or the bound must be made exact.

## 3. What is measured, and prices by estimate (nothing measured yet)

About 10,000 cycles an evaluation on AVX2, search included (`docs/pawn-pairs.md`), so **1% = 100 cycles an evaluation**. Assumed: 5 cycles a line from L2, 11 from the shared cache; changes an evaluation are guesses until counted.

| Arm | Facts | Rows, columns | Changes an evaluation | Estimate |
|---|---|---|---|---|
| `files-M` | per file, for each side: passed pawn, isolated, doubled, no pawn; and a pair of blocked pawns. 9 by 8 | 72 x 512 | 0.8 | 1.0% |
| `files-S` | the same | 72 x 16 | rebuilt | 0.6% |
| `king-M` | for each king: squares round it that are attacked (0 to 8), attacked and not covered (0 to 8), queen reach among pawns only (16 steps), a safe check by knight, bishop, rook, queen | 76 x 512 | 2 | 2.2% |
| `mob-M` | squares reached by each knight, bishop, rook, queen, not own, not covered by pawns | 256 x 512 | 4 | 4%; 1.2% on 64 columns |
| `all-S` | files, king, mobility, loose pieces by kind | 444 x 16 | rebuilt | 2% |
| `ctrl-M64` | each square: covered by own pawns, by theirs; attacked by pieces of one side only, the other only, both | 320 x 64 | 12 | 2% |
| `wings-H` | second set of heads when the kings stand on different halves | 16 heads | | 0 to 1% |
| `rams-H` | second set of heads with two or more blocked pawn pairs | 16 heads | | 0 to 1% |
| calibration | no relations; relations (base); base + pawn pairs; base + through-blocker rows | | | known |

AVX-512 makes finding the facts faster (rotates, VPTERNLOG, VPOPCNTQ), not the lines; all facts are exact bit operations, so the value is the same on AVX2 and NEON.

## 4. Instrument and bars (fixed 1 January, before any result)

**Nets:** `tools/nnue-trainer` from `pawn-speed-0101`, 128 columns, relations on half of them, head as in the engine, from nothing; same data, order, seed and steps in every arm; at least 2 seeds at first, 4 for whatever is recommended or closed. The best one or two again at 256 columns. Judged on val-g13 (never trained on) by the quantised loss at the end.
**Error bars:** the differences arm less base, paired by seed; their spread over seeds pooled over all arms; 95%.
**Scale:** Elo at equal nodes = 16.1 x (gain of the arm / gain of pawn pairs in the same nets). Checked with the through-blocker rows, which played +9.2, and the relations, +79.9. A factor of 2 either way is to be expected, and small nets favour facts that are quick to learn.
**On the clock:** that less 1.1 a percent of time, measured in the engine on AVX2.

**The instrument can see** if (a) relations beat no relations by at least 3%; (b) pawn pairs beat the base with the interval above 0; (c) a planted effect on the target, made from the `files` facts and sized like the pawn pairs' gain, is found to at least half by `files-M` and not by its shuffled twin. If (a) or (b) fails, only prices and designs are reported.
**Control for every arm that gains:** the same facts taken from another position with the same number of pieces. Its gain is taken off the arm's.

| Verdict | Rule |
|---|---|
| **PASS**, recommended for a 1/10 arm on the card | gain at least a third of the pawn pairs' (about +5 at equal nodes), lower end above a sixth, above its control; measured cost under 2%; sum above 0 on the clock |
| **CLOSED** | upper end of the gain below a tenth of the pawn pairs' (under +2 at equal nodes), and the instrument can see |
| **MARGINAL** | everything else; described as a candidate for a bundle |

**Expected (guesses):** `files-M` passes with 35%; `ctrl-M64` 15%; `king-M` 12%; `mob-M` 10%; heads 7% each; the S forms 5%.

### Changes before any result (1 January, 01:20 UTC; two wishes of the coordinator, and the data)

- **The cheapest form of each idea, and all of them together.** New form **L**: as M, but the rows feed an eighth of the relation columns: 64 of 512, one line a row (16 of 64 in the 128-column nets, a quarter there, or too little would be left to see). Arms `files-L`, `king-L`, `mob-L`, `loose-L`, `ctrl-L` and **`bundle-L`** (all five). `mob-M` is dropped for `mob-L`.
  A verdict of its own for the cheap ones: **BUNDLE** if the point estimate is above 1.1 times the measured cost in percent and its control gains nothing; they are recommended only together, and the bundle arm must itself meet PASS or beat its cost with the lower end.
- `heads16`: 16 heads by number of men alone, the control for `wings-H` and `rams-H`. `pairs+files-M`: whether file facts still add something where pawn pairs are in.
- **Data:** about 250 million positions, 54% Lc0 (January, February, April, May, June 2024) and 46% our own (`ci9`, `local`), the shares of the production list without its shuffled old pool, as whole chunks (each ends where a game ends) spread evenly over each file.
- **Held out by game:** other chunks of the same files, less every position that is also in the training part or occurs twice. All choices between variants use this set (**H**); **val-g13** (**V**) judges only what was chosen on H. Bars apply to both: PASS needs H and V, CLOSED the upper end on both.

- **Castling rights, corrected (01:30 UTC).** "Cannot be trained" in section 2 is wrong: the files are in game order, so a right is gone once king or rook was seen away from home earlier in the game. Rule, fixed by the coordinator before the count:
  first count how often the board hides a lost right (king and rook at home, right gone), over all positions and by men on the board; **under about 1% of positions: dropped.**
- **Beside pawn pairs (03:10 UTC, before any result; the coordinator's question).** Pawn pairs on a quarter of the free columns keep about 71% of their gain at 3.5% of time (`pawn-speed-0101`), which leaves 384 columns (192 of each half) without inputs beyond the pieces.
  Arms: `pairs4` (that form), `pairs4+files-R` and `pairs4+bundle-R` (file facts, or all five sets, on the columns left), judged against `pairs4`; `files-R` alone. There the 16-bit room is no concern.

### Width ladder (1 January, 03:45 UTC; before any net with an input of this study was trained)

Reason, from `bet-destinations-1231`: at 128 columns 24 masks take 7.4% off the error and the relations only 2.5%; on the full net the same masks recover 3% [3, 4] of what the relations bring. A wide net works such facts out for itself, so narrow nets overrate them.

1. **Order check.** At 128 columns the calibration arms must come out as relations > pawn pairs > through-blocker rows, as in games (+79.9, +16.1, +9.2). If they do not, no gain at 128 columns is turned into Elo; such nets can then only rule inputs out.
2. **Stage 1, 128 columns, one seed:** every arm, to choose at most three, on H. An arm that gains nothing here is unlikely to gain in a wider net; a gain here is only a ticket to stage 2. The second seeds planned above go to the ladder instead.
3. **Stage 2, 128, 256 and 512 columns** (512 as the hours allow): base, pawn pairs, the chosen arms. Reported: the gain in percent at each width and its share of the pawn pairs' gain at the same width.
4. **Bar, tighter than before:** PASS needs the bars of section 4 at the widest net trained, and a share of the pawn pairs' gain that does not fall by more than a third from 128 to the widest. An input whose own gain in percent falls faster than the pawn pairs' is **not recommended**; at most it is MARGINAL.
5. Judging on the full net with its small layers trained on is possible for form S and the heads only; done if one of them is among the best.

## 5. Results

### Castling rights: dropped (03:45 UTC)

The board hides a lost right in 0.44% of positions of Lc0 games (two months, 54 million positions). In our own files 3.7 to 4.1%, but 3.2 to 3.3 points of that (two files split) come from games whose random opening moves had already moved king or rook before the first record. Without them 0.7 to 0.8%. Under the 1% of the rule.

### Prices, measured (AVX2, Broadwell, rows of zeros, same tree, 44 rounds at depth 12; a copy of the base: +0.7% [-1.8, +1.6])

| | Estimate | Measured |
|---|---|---|
| file facts alone, not used | | +1.6% [-0.9, +3.5] |
| `files-L` | 1.0 | **+2.1%** [+1.2, +2.8] |
| `files-S` | 0.6 | +2.6% [+0.6, +3.6] |
| `files-M` | 1.0 | +4.7% [+1.6, +6.4] |
| `loose-L` | | +4.4% [+2.9, +5.8] |
| `king-L` | | +6.5% [+4.8, +8.0] |
| `mob-L` | 1.2 | +6.8% [+5.1, +8.2] |
| `ctrl-L` | 2 | +9.0% [+7.2, +10.4] |
| all five sets' facts alone, not used | | +5.2% [+4.1, +7.2] |
| `all-S` | 2 | +10.4% [+9.0, +13.5] |
| `bundle-L` | | +21.7% [+19.6, +23.4] |

The first version of this code cost far more (+10% for `files-L`), because it cleared 4.8 KB of lists at each evaluation. **My estimates were 2 to 6 times too low:** I priced lines and left out finding what changed: loops of unpredictable length over a few bits, for both sides.
Rows on 64 columns hardly load anything, and still cost 2 to 7% beyond the facts. So "no missed line" is not "cheap"; few changes an evaluation is.

### Order check at 128 columns, one seed: passed

| | H | gain | V (val-g13) | gain | in games |
|---|---|---|---|---|---|
| no relations | 0.028397 | | 0.024049 | | |
| base (relations) | 0.027210 | 4.2% | 0.022919 | 4.7% | +79.9 |
| base + pawn pairs | 0.026798 | 1.5% | 0.022557 | 1.6% | +16.1 |
| base + through-blocker rows | 0.027143 | 0.25% | 0.022804 | 0.5% | +9.2 |

### Stage 1: 128 columns, one seed, 100 million positions (08:27 UTC)

Gain in percent of the base's loss. One seed: differences of a few tenths are not settled, and how much two seeds differ is not yet measured.

| Arm | H | V | Price | |
|---|---|---|---|---|
| pawn pairs, all free columns | 1.51 | 1.58 | 8% (other study) | |
| pawn pairs on a quarter (`pairs4`) | 1.14 | 1.40 | 3.5% (other study) | 76% and 88% of them |
| **`files-M`** | **1.12** | **1.61** | 4.7% | |
| `files-L` | 0.79 | 0.81 | 2.1% | |
| `files-S` | 0.49 | 0.69 | 2.6% | dominated by `files-L` |
| `bundle-L`, five sets | 2.00 | 2.47 | 21.7% | cannot pay: even at the pawn pairs' rate (10.7 Elo a percent at this width, too kind) +21 against -24 |
| `all-S`, four sets | 1.39 | 1.59 | 10.4% | the same: +15 against -11 at a rate that is too kind |
| `mob-L` | 0.73 | 0.83 | 6.8% | +8 against -7, the same |
| `loose-L` | 0.68 | 0.63 | 4.4% | +7 against -5, the same |
| `king-L` | 0.55 | 0.83 | 6.5% | below its price |
| `ctrl-L` | 0.19 | 0.31 | 9.0% | far below its price |
| `rams-H` | 0.11 | 0.71 | not priced | H and V disagree |
| `wings-H` | -0.11 | 0.14 | | nothing beyond `heads16` |
| `heads16`, control | 0.02 | 0.18 | | |
| `pairs4+files-R` over `pairs4` | 0.39 | 0.53 | | file facts add a third of what they bring alone |

### Stage 2: choice and expectation, before any net of it (08:35 UTC)

**Chosen on H and price: `files-M`, `files-L`, and `pairs4+files-R`** (with `pairs4` as its base). `mob-L`, `loose-L` and `all-S` only break even at a rate known to flatter narrow nets, so they are not chosen.

- `plumstead`: 256 columns, all of base, `pairs`, `files-M`, `files-L`, `pairs4`, `pairs4+files-R`; then the controls (`files-M` with another position's facts; the planted signal), a second seed at 128, and at 256 as the hours allow.
- `madrid`: 512 columns, the same six nets. No comparison crosses machines. Same trainer source and data, by hash.
- **Expected (guesses).** Pawn pairs 1.1% at 256 and 0.9% at 512 (0.74% at full width, known). `files-M` 0.7% and 0.45%, so its share of the pairs' gain falls from 74% to about 50%: at the edge of the rule. `files-L` 0.45% and 0.3%. File facts beside `pairs4` 0.25% and 0.15%.
  Chance that `files-M` alone keeps its share within the rule: 40%; that file facts beside the pairs are worth more than they cost: 20%.

### Width ladder, first part (10:11 UTC; one seed a width, gain in percent of the base's loss, H / V)

| Columns | base's loss, H / V | `files-M` | pawn pairs |
|---|---|---|---|
| 128 | 0.027210 / 0.022919 | 1.12 / 1.61 | 1.51 / 1.58 |
| 256 | 0.026820 / 0.022515 | 0.80 / 0.79 | 1.26 / 1.54 |
| 512 (other server, own base) | 0.026601 / 0.022291 | 0.76 / 0.91 | training |

Last net at 128 in stage 1: `pairs+files-M` over `pairs` 0.32 / 0.82.

### Prices, second run (60 rounds at depth 12; a copy of the base -0.1% [-1.2, +1.4])

| | |
|---|---|
| **`files-J`: `files-M` with its rows in the relations' own pass over the sums** | **+3.0%** [+1.5, +4.1] |
| `files-L` | +3.0% [+1.7, +4.3] |
| `files-S` | +2.2% [+1.3, +3.0] |
| `loose-J`, `king-J`, `ctrl-J` | +4.4%, +7.6%, +22.6% |

So the gain of 512 columns costs no more than 64 columns do: adding a row in a pass that runs anyway is nearly free, a second pass is not. `files-L` has no reason left. A leaner form (facts in 16 bytes of padding, nothing done where none changed) is built and not timed yet.
Engine side and card port: branch `cheap-inputs-cuda-0101`. The engine loads nets with the 72 rows and agrees with the CPU trainer on 2,000 positions with random rows (mean 0.25 centipawns, most 0.50, which is rounding).

### The case that counts: beside pawn pairs. Rule, 10:20 UTC, before any net with pawn pairs on a quarter of the columns at 256 or 512 was looked at

The pawn pairs' second seed gained too (-0.53%), so the next net probably has them. The rule is the coordinator's:

- **Going on to an arm on the card needs a gain of file facts beside pawn pairs, above that of the shuffled control, worth more than its measured time at 1.1 Elo a percent.** Worth = 16.1 x (arm less its shuffled twin, both over `pairs4`) / (pawn pairs over base), at the same width, both in percent of loss.
- **Otherwise file facts go into the drawer,** for a net without pawn pairs, and the card port is not reviewed.
- How it is read: on H, mean of the seeds, at 256 columns; V and 512 columns must have the same sign and may not turn the verdict (worth below cost there too means no). The time is the middle of its interval; the upper end is given beside it.

Two forms, each against its own price, because they differ in cost: **`pairs4+files-R`** (on the 384 columns that the pairs leave; sums of their own, a pass of their own) and **`pairs4+files-M`** (on the relations' columns, in the relations' pass, which costs nothing extra). The second was not in the plan and is added now, in place of `files-L`, which no longer has a purpose. Two forms mean two chances: the better one counts only if its second seed agrees.

Order on `plumstead` (until 17:00): 256 columns `pairs4`, `+files-R`, `+files-M`, both shuffled twins, prices, second seeds, then the planted signal at 128. On `madrid` (until 20:30): the same at 512.

### Beside pawn pairs, first seed (12:53 UTC). H / V

| Columns | pairs over base | `pairs4` over base | `+files-R` over `pairs4` | `+files-M` over `pairs4` | shuffled R, M over `pairs4` |
|---|---|---|---|---|---|
| 128 | 1.51 / 1.58 | 1.14 / 1.40 | 0.39 / 0.53 | | |
| 256 | 1.26 / 1.54 | 0.99 / 0.89 | **0.53 / 1.02** | **0.30 / 0.52** | -0.26 / -0.05, -0.27 / +0.17 |
| 512 | 1.33 / 1.56 | 0.87 / 0.96 | **0.57 / 0.85** | training | training |

Price beside `pairs4` (60 rounds, a copy -1.1% [-2.2, +2.4]): `files-M` in the relations' pass **+1.3%** [-0.3, +2.9]; the same rows in a pass of their own +2.4% [+0.6, +4.3]. `files-R` itself is not built: it needs that pass and sums of its own, so more than 2.4%.
`pairs4` itself cost 5.9% [4.3, 7.1] over main here, not 3.5%.

**A flaw in the formula of the rule, seen now.** The shuffled twins do harm on H. "Arm less twin" therefore counts that harm as a gain of the arm. The verdict will use the plain gain over `pairs4`, which is stricter; the twin only has to gain nothing. Both figures are given.

**A third form, added after these results (so it starts as an afterthought): `pairs4+files-Q`**, file facts on the same quarter of the columns as the pairs. Both depend on the pawns and the kings' halves alone, so their sums can lie together in the pairs' table: nothing more to load, a few rows of two lines when a structure is new. Expected price under 0.5%.
It is judged by the same rule, needs its own shuffled twin and a second seed that agrees, and my guess is that it keeps half of what `files-R` gains.

### King zone, mobility and loose pieces again. Bar, 13:25 UTC, before any of these nets

The owner's rule of today: no input is dropped for its time before real speed work, or at least a worked-out floor of that time. These three were set aside at 128 columns for prices of a first version (+6.5, +6.8 and +4.4%). Square control stays closed: its gain itself was too small.

- **Base:** `pairs4+files-R` at 256 columns, the form of tonight's arm. Each of the three, and all three together.
- **Where the rows go:** first on the free columns beside the file facts, where file facts gained most (0.53 against 0.30). What gains there is trained on the relations' columns too, where its rows cost no pass of their own.
- **Worth** = 16.1 x plain gain over this base / 1.26 (the pawn pairs' gain in percent at 256, H): 0.1% is 1.3 Elo.
- **What an input must gain to be worth speed work.** A floor cannot be under 1% for facts that change with most moves (they must be found and compared at every evaluation; file facts alone took about 1 to 1.5), and the work itself should leave something:

| Gain, H, mean of two seeds | Verdict |
|---|---|
| **0.25% or more** (3.2 Elo); all three together **0.45%** or more (5.8 Elo); V above 0; the shuffled twin gains nothing | a floor is worked out. Engine code only if the worth exceeds 1.1 x the floor in percent by at least 1 Elo |
| 0.10 to 0.25% (0.20 to 0.45%) | marginal: kept as a candidate for a bundle, with its floor written down |
| under 0.10% (0.20%) | closed **for its gain**, not its price |

- One seed first. Under 0.05% in the first seed: no second one. The noise of a seed is taken from the second seeds now running, and if it is larger than 0.1% these limits cannot be told apart and I say so.
- **Expected (guesses):** mobility 0.25%, loose pieces 0.2%, king zone 0.15%, all three 0.4%. Chance that at least one passes: 45%; that one is worth its real time in the end: 15%.

### A count for another idea: pawns of each wing under a key of their own (13:45 UTC; asked for by the coordinator, third idea of docs/compiled-lines-2027-01-01.md)

Hit rate per evaluation of the net in real searches: `bench 14` (917,504 evaluations) and three games of our engine against itself at 20,000 nodes a move, table kept through the game (0.5 to 0.7 million each). Keys are the pawns alone, without the kings' halves. Direct-mapped, lowest and highest of the four logs; `wings.py`, `play_log.py`.

| Entries | all pawns | a wing, mean of two lookups | misses an evaluation, both wings | 4-way, a wing |
|---|---|---|---|---|
| 1,024 | 87.6 to 90.3% | **97.4 to 98.5%** | 0.030 to 0.051 | 98.3 to 99.2% |
| 4,096 | 91.0 to 93.9% | **98.6 to 99.2%** | 0.017 to 0.028 | 99.1 to 99.5% |
| 16,384 | 92.9 to 95.3% | **99.0 to 99.4%** | 0.011 to 0.021 | 99.1 to 99.5% |

48 to 52% of evaluations see all pawns as the one before; a single wing 67 to 74%. The bar was 96%: cleared at every size. At half a node a miss, 4,096 entries cost 0.9 to 1.4% of a node an evaluation, before lookups and mixing. It says nothing about what such an encoder would gain.

### Beside pawn pairs: second seed at 256, shuffled twin at 512 (14:08 UTC). Gain over `pairs4`, H / V

| | 256, seed 1 | 256, seed 2 | mean | 512, seed 1 |
|---|---|---|---|---|
| **`files-R`** | 0.53 / 1.02 | 0.52 / 0.70 | **0.53 / 0.86** | 0.57 / 0.85 |
| its shuffled twin | -0.26 / -0.05 | | | +0.08 / +0.14 |
| `files-M` | 0.30 / 0.52 | training | | 0.30 / 0.55 |

**Gain side of the rule for `files-R`: met.** Worth at 256 columns, plain gain: 6.7 Elo on H, 9.0 on V (pawn pairs = 16.1); at 512 it is 6.9 and 8.7. The twin gains nothing at 256 and 0.08 / 0.14 at 512, a seventh of the arm's gain. So it stands as long as it costs under about 6% of time.
The price of the form now in the engine (in the pawn pairs' table, branch `pairs-xray-0101`) is the other agent's to measure; the rule is applied in full when it is known.
The two seeds differ by 0.02 on H and 0.3 on V: H, with four times the positions, is the steadier of the two.
The remaining 512-column nets (second seeds, twin of `files-M`) were dropped: `madrid` was needed for another study.

### Verdict on file facts beside narrow pawn pairs (`files-R`): the rule is met, an arm on the card follows

| | |
|---|---|
| Gain over `pairs4`, 256 columns, two seeds (H / V) | 0.53 / 0.86% |
| Worth at equal nodes, pawn pairs = 16.1 | about +7 (H), +9 (V) |
| Time, measured by the agent of `pairs-xray-0101` on another server (AVX2, whole-game positions, two builds; `docs/pairs-files.md` there) | pairs alone +3.6 to +4.4%, with file facts +7.1 to +7.3% over main: **about 3.3%, or 3.6 Elo** |
| Left | **about +3 to +5 Elo** |

Limits, so that nobody takes this for more than a ticket to the arm:
- The worth is a share of loss in nets of 256 columns turned into Elo by one known gain (pawn pairs). Loss foretells Elo loosely; a factor of 2 either way is possible, and at half the worth nothing is left.
- The bar of section 4 (under 2% of time) is **not** met. The coordinator's later rule (worth above cost) is; it was written before these nets were looked at.
- The shuffled twin has one seed at each of two widths. At 512 columns it gained 0.08 / 0.14, so up to a seventh of the gain may be no knowledge about pawns at all.
- The price is a difference of two prices of some points' spread, on AVX2 only; AVX-512 is not measured.
- Nothing was tested at full width. The games of the arm `pf-s2` at 1/10 scale decide.
- **The rival is not narrow pairs but wide ones,** which cost the same time (+6.9 to +7.6% in the bench) without file facts. Against them `pairs4+files-R` leads by only 0.27 / 0.37% at 256 and 0.10 / 0.24% at 512 columns, one seed: on my scale 1 to 4 Elo, and shrinking with width. The arm is judged against wide pairs for this reason (`docs/pairs-files.md`).

### `files-M` beside narrow pairs, second seed (14:27 UTC)

Seed 2: 0.40 / 0.19, seed 1: 0.30 / 0.52, mean **0.35 / 0.36** at 256 columns (512, one seed: 0.30 / 0.55).

| Beside narrow pairs, 256 columns, two seeds | Worth, H / V | Time | Left, H / V |
|---|---|---|---|
| `files-R`, in the pairs' table | +6.7 / +9.0 | 3.3% (game positions) = 3.6 | +3.1 / +5.4 |
| `files-M`, in the relations' pass | +4.5 / +3.7 | 1.3% [-0.3, +2.9] (bench) = 1.4 | +3.1 / +2.3 |

On the clock the two are not told apart: the weaker form is also the cheaper one, and the two prices come from different servers and positions. `files-R` stays the choice for the arm, whose first games are at equal nodes. If it gains there and falls short on the clock, `files-M` is the next thing to try.

### Do these inputs memorise? Training against held-out gain (15:20 UTC; asked for after a finding of net-pairs-0101)

Finished nets of 256 columns on a million of their own training positions and a million held-out ones, both drawn with the trainer's filter (`gap.py`). Gain in percent over the control:

| Arm over its control | Training | Held out | Training less held out |
|---|---|---|---|
| `files-M` over base | 0.95 | 0.96 | -0.01 |
| `pairs` over base | 1.44 | 1.92 | -0.47 |
| `pairs4` over base | 0.96 | 1.56 | -0.60 |
| **`files-R` over `pairs4`**, seeds 1, 2 | 0.58, 0.76 | 0.54, 0.82 | **+0.04, -0.05** |
| `files-M` over `pairs4`, seeds 1, 2 | 0.62, 0.78 | 0.20, 0.78 | +0.42, +0.01 |
| `files-Q` over `pairs4` | 0.21 | 0.09 | +0.11 |

No arm gains clearly more in training than held out: 72 rows that are met all the time leave nothing to learn by heart. The one wide gap (`files-M`, seed 1) is not there in seed 2, so a gap under about 0.4 is noise of a seed. No repeat on the less related mix is needed. The held-out sample is filtered as in training, so its gains differ a little from those on H, which is the whole set.

### `files-Q`, file facts on the pairs' own quarter of the columns (14:55 UTC)

0.15 / 0.22% over `pairs4`, one seed: a quarter of `files-R`'s gain, not the half I guessed. Worth about 2 Elo for next to no time, and no engine was built. No second net, as agreed: `files-R` in the same table does more. Where a fact goes matters again: columns already full of pairs have little room for it.

### King zone, mobility, loose pieces beside pawn pairs and file facts: first seed (17:57 UTC)

256 columns, free columns, over `pairs4+files-R`. Bar: 0.25 on H (0.45 together), two seeds.

| | H | V | own training positions | held out, same filter |
|---|---|---|---|---|
| **all three** | **2.03** | **2.20** | 2.42 | 2.88 |
| mobility | 0.82 | 0.89 | 0.99 | 1.20 |
| loose pieces | 0.56 | 0.55 | 0.77 | 0.73 |
| king zone | 0.45 | 0.37 | 0.67 | 0.61 |

Singly they sum to 1.83: they add up. Against my guesses (0.25, 0.2, 0.15, 0.4) they are three to five times larger. **No memorising:** the gain on held-out positions is as large as on training positions or larger, so the less related mix is not needed.

**By number of men** (share of all positions, gain in percent there, share of the whole gain), `bymen.py`:

| Men | 2-7 | 8-12 | 13-16 | 17-20 | 21-24 | 25-28 | 29-32 |
|---|---|---|---|---|---|---|---|
| positions | 12.8 | 18.2 | 14.5 | 12.6 | 12.5 | 14.1 | 15.4 |
| **all three, gain** | 3.25 | 2.89 | 3.18 | 3.44 | 2.24 | 0.96 | 0.38 |
| share of the gain | 6 | 18 | 21 | 24 | 18 | 9 | 4 |
| mobility, gain | 2.18 | 1.32 | 1.21 | 1.04 | 0.85 | 0.44 | 0.16 |
| loose pieces, gain | 0.54 | 0.53 | 0.92 | 0.99 | 0.73 | 0.33 | 0.12 |
| king zone, gain | 0.36 | 0.93 | 0.95 | 0.97 | 0.40 | -0.05 | -0.07 |
| for comparison, pawn pairs over base: gain | 2.59 | 2.14 | 2.29 | 1.20 | 0.96 | 0.80 | 0.38 |
| share of it | 8 | 22 | 25 | 14 | 13 | 12 | 7 |

55% of the gain of all three lies at 17 men or more, 45% of that of pawn pairs. So the scale (pawn pairs = 16.1) does not flatter them through endings.

**Price: what changes.** Rows that go or come, an evaluation and side: our own games (three, 20,000 nodes a move; lowest and highest) and the bench.

| | games | bench | any change, games |
|---|---|---|---|
| king zone | 1.2 to 2.4 | 2.2 | 37 to 62% |
| loose pieces | 1.1 to 1.4 | 1.3 | 62 to 69% |
| mobility, piece by piece | 5.8 to 6.5 | 5.5 | 97 to 99% |
| mobility as counts: a row names side, kind and number but no square, so equal ones cancel | 5.4 to 6.0 | 5.1 | |
| the same, one row of differences where a count moves by 1 or 2 | **3.4 to 3.7** | 3.3 | |
| for comparison, relations | | 9.3 | |

**Floor on AVX2, worked out, in cycles an evaluation (100 = 1%), both sides.** Shared already: the attack sets of all pieces, which the relations keep for every square.

| Step | first form | floor |
|---|---|---|
| facts: unions of about 10 attack sets, their sizes, 3 slider looks a king, 20 counts: about 400 instructions | 150 | 120 |
| finding: 15 words compared, 7 to 9 changes, 2 to 3 wrong guesses of branches | 80 | 70 |
| rows: 18 of 512 bytes; floor 13 of 384 bytes (the free columns without the pairs'), all near | 330 | 170 |
| sums: kept apart (2 KB read and written), then added to the pawns' | 130 | 60 |
| **together** | **about 700, 7%** | **about 420, 4 to 4.5%** |

A floor is a sum of guesses a step; today's prices were 2 to 6 times my first estimates, which had left out the finding, now counted. The move ordering works out unions of the same attack sets after the evaluation (`State::maps`); kept, they save some 40 instructions there. AVX-512 halves rows and sums.

**First engine form:** branch `piece-facts-0101` (b67b18d6), `src/rel/men.rs`. Exact against the trainer on 20,000 positions of walks through games with random rows (mean 0.25 centipawns, most 0.50), and its updates against a definition that works square by square. ARM only so far. One change of definition, made in the trainer too: of one kind, at most three pieces with the same mobility count.

### Shuffled twin of the three, and the first engine's price (19:21 UTC)

**Twin: -0.14 / -0.19%** over `pairs4+files-R` (H / V), against +2.03 / +2.20 for the real facts. The gain is in what they say.

**Price of the first engine form, measured: +34.5% ± 0.9 on AVX2** (`plumstead`, 56 positions of our own games, 30,000 nodes each, 10 rounds, rows of zeros, over the shape of `pf-s2`; a copy -0.1 ± 0.8, wide pairs 0.0 ± 0.9, main -7.9 ± 1.2). Not the 7% I had reckoned, so **the floor of 4 to 4.5% above is not to be used.**
Counters on the desktop (bench 13, Zen 5), AVX2 path: 22% more instructions, 20% more cycles, 30% more mispredicted branches, 37% more first-level misses; AVX-512: 16, 20 (two runs: 22, 18), 39, 42%. Left out of the reckoning: the lines. 18 rows of 512 bytes and 2 KB of sums a ply do not stay near on a server with 256 KB of second-level cache.

**What follows for the second version (not built; tomorrow, after the arm's loss):** fewer columns. On 64 neurons of each half a row is two lines; then all of the about 23 active rows can be added afresh at each evaluation, without sums a ply, without finding what changed.

**Queued for the night, 256 columns unless said, seed 1:** the three on 16 of the 48 free columns of each half (`F+three/16`, at full width 64 of 192) and on 8; the three at 512 columns; the sets two by two; the three on the relations' columns. To be read as the other small nets: gain over `pairs4+files-R`, H first. A narrower form is worth building if it keeps at least two thirds of the gain.

### What each of the three sets costs in the first engine form (19:31 UTC)

Eight builds (branch `piece-price-0101`, `MEN_SETS`), same tree (1,039,898 nodes), desktop, user-mode counters of `bench 13`, least of three runs, percent over the build that works out none of the three. That build still keeps and adds their sums, so what all sets share is **not** in the table: about a further 6% of instructions.

| Worked out | Gain H, seed 1 | AVX2 path: instructions | mispredicted branches | first-level misses | AVX-512: instructions |
|---|---|---|---|---|---|
| loose pieces | 0.56 | **+2.9** | +2.0 | +0.9 | +2.8 |
| king zone | 0.45 | +5.9 | +6.7 | +5.6 | +5.9 |
| mobility | 0.82 | +7.7 | +16.1 | +10.6 | +6.3 |
| king zone, loose | | +8.9 | +9.5 | +7.1 | +8.8 |
| mobility, loose | | +11.4 | +19.0 | +13.6 | +10.2 |
| king zone, mobility | | +13.5 | +18.1 | +16.6 | +12.1 |
| all | 2.03 | +16.2 | +39.5 | +20.9 | +14.7 |

**Cycles are not given:** the machine plays and trains beside this, and runs of one build differ by up to 20%.
**Read:** loose pieces are the cheapest by far for what they gain; mobility gains most and costs most, above all in branches; the king zone is the dearest for its gain. If one set has to go, it is the king zone: the other two hold 1.38 of the 1.83 that the three sum to singly. The nets of two sets train tonight.

### King zone, mobility, loose pieces together: second seed (19:53 UTC). GO for the card arm

| Over `pairs4+files-R`, 256 columns | H | V |
|---|---|---|
| seed 1 | 2.03 | 2.20 |
| **seed 2** | **2.15** | **2.22** |
| mean | **2.09** | **2.21** |
| shuffled twin, seed 1 | -0.14 | -0.19 |

The bar of 0.45% for the three together is met more than four times over, and the coordinator's condition (twin near zero, second seed above half of the first on both sets: 1.02 and 1.10) in full. On the scale of pawn pairs (1.26% = 16.1 Elo) the mean is +27 on H and +23 on V at equal nodes; an upper figure, as wide nets know part of it.

### The three do not shrink with width, and most of the gain fits on a third of the columns (21:58 UTC)

Over `pairs4+files-R` of the same width, H / V:

| Columns | all three | pawn pairs over base | shuffled twin |
|---|---|---|---|
| 256, seeds 1, 2 | 2.03 / 2.20, 2.15 / 2.22 | 1.26 / 1.54 | -0.14 / -0.19, -0.19 / -0.34 |
| **512, seed 1** | **2.09 / 2.25** | 1.33 / 1.56 | |
| 256, on 16 of the 48 free columns of each half (64 of 192 at full width), seed 1 | **1.67 / 1.87** | | |

- The ladder's rule (the share of the pawn pairs' gain may not fall by more than a third) is met: 162% at 256, 157% at 512 on H.
- On a third of the free columns 82% (H) and 85% (V) of the gain is left, above the two thirds I asked for: this is the form to build. A row is then two lines instead of eight.
- The base at 512 was trained on `madrid`, this net on `plumstead`. The trainer gives the same bytes on both (one small net each, with other numbers of threads), so they may be compared, which the earlier rule excluded as a precaution.

### The narrow form at 512 columns: bar, 22:28 UTC, before the net

Asked for by the coordinator: the three on 32 of the 96 free columns of each half (a third, as 64 of 192 at full width), against the same 512 base (`pairs4+files-R`, 0.026220 / 0.021890), seed 1. **If it keeps two thirds of the full form's 2.09 / 2.25%, so at least 1.39 on H and 1.50 on V, it becomes the engine's second version and the next card arm.** Expected: 1.65 / 1.8, as at 256 columns (1.67 / 1.87).

### The narrow form at 512 columns: passed (23:26 UTC)

| Over `pairs4+files-R` | 256 columns | 512 columns | bar at 512 |
|---|---|---|---|
| the three on all free columns | 2.03 / 2.20, 2.15 / 2.22 | 2.09 / 2.25 | |
| **on a third of them** | 1.67 / 1.87 | **1.89 / 2.08** | 1.39 / 1.50 |
| share kept | 82 / 85% (seed 1) | **91 / 92%** | 67% |
| mobility and loose pieces alone, all free columns | 1.46 / 1.55 | | |

The wider net loses less by narrowing. So the engine's second version, and by the coordinator's rule the next card arm, is this form: 64 of the 192 free columns of each half at full width, rows of 128 bytes instead of 512. One seed at each width.

**Card arm `pieces-s2` (the full form):** all checks on the card passed at 23:19 UTC (the control's trainer byte for byte with the new sets off, the new rows against the host, engine against trainer on 2,000 positions, 238 of 258 possible facts with weights and none of the impossible); training since then, end about 04:00 UTC.

### The night's other nets, 256 columns, over `pairs4+files-R` (2 January, 02:00 UTC)

| | H | V |
|---|---|---|
| all three, all 48 free columns of each half, seeds 1, 2 | 2.03, 2.15 | 2.20, 2.22 |
| **on 16 of them, seeds 1, 2** | **1.67, 1.93** | **1.87, 2.01** |
| **on 8 of them, seed 1** | **1.63** | **1.78** |
| on the relations' columns instead, seed 1 | 2.04 | 2.24 |
| mobility and loose pieces | 1.46 | 1.55 |
| king zone and mobility | 1.32 | 1.48 |
| king zone and loose pieces | 1.20 | 1.10 |

- **Narrower still holds:** 8 columns of each half keep as much as 16 in the same seed. At full width that is 32 of 192, so a row of 64 bytes: one line. Not yet trained at 512 columns.
- **Two seeds for 16 columns:** mean 1.80 / 1.94, 86 / 88% of the full form.
- **Place does not matter for these facts:** on the relations' columns they gain the same. File facts lost almost half there (0.35 against 0.53). That leaves a choice to the engine: rows in the relations' own pass and no sums of their own, but little 16-bit room, or a narrow block apart.
- **No pair of sets replaces the three:** each set taken away costs 0.6 to 0.8 on H, more than it brought alone.
