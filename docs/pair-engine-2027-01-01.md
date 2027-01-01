# An engine for any list of pairs (1 January 2027)

Branch `pair-engine-0101`. The engine half of [learned pairs](learned-pairs-2027-01-01.md): a net's file names the pairs of men it wants as inputs, and the engine compiles the list when it loads the net.

## Design, written before the other branches were read

**An input** is the trainer's (`tools/nnue-trainer/src/found.rs`): two men, each one of 768 (own or enemy, kind, square, as one side sees them), and a class: 0, 1, or 2 and more men between them on a common line; 0 off a line.

**Tables**, by man:

- a block of 128 bytes, two lines: 768 bits for its partners in any class, and where the numbers of its partners of each kind start. All men: 96 KB, whatever the list.
- its partners' numbers, 4 bytes each, next to each other: the first row of the pair, and which of the three classes have one (rows of a pair are neighbours). Each pair stands with both of its men, so a man that moves reads one place only. 20,000 pairs: 160 KB at most.

**An update** from a position whose sums are known, for the squares that differ:

1. Each man that left: the lines through its square (queen's reach, then the reach behind the first men) give the class of every other man at once. For each side: 12 words of its block AND the 12 boards of pieces, OR of all: its partners. One step for each partner. Men dealt with before are left out, so a pair of two that left counts once.
2. The same for each man that came, on the new board.
3. Each square that was filled or emptied: for the four lines through it the two nearest men that stayed, on each side; the pairs (1,1), (1,2), (2,1). Old and new class from the men between. Equal: nothing. A pair counts at the first such square between its men only. Found once for both sides.
4. The rows join the lists of the relations if they feed the same columns, and go through the same pass over the sums. On fewer columns they have a pass of their own over the first of these sums.

Delayed, skipped and sideways updates, null moves and undone moves need nothing new: the update goes from any board to any board, as for the relations. A king that crosses the middle starts from the last position its side was rebuilt for.

**Attack relations are pairs of class 0** on the right geometry. Two men that attack each other are two relations but one pair, so the general list has 58,738 rows for the relations' 75,040. Their rows cannot simply be added up for the shipped net: in 11,606 of the 13,062 mutual pairs some sum leaves 8 bits.

## The floor on paper

1% of a node is about 105 cycles an evaluation on the AVX2 servers (5,900 cycles a node, 0.56 evaluations a node). R is the number of rows changed an evaluation, both sides added up, in and out. All in % of a node, from the measured split of the relations ([attack-inputs-cheaper](attack-inputs-cheaper-2027-01-01.md): 18.6 rows cost 13.6 of waiting, 6.9 of adding, 5.1 of numbers).

| Columns | 64 | 128 | 256 | 512 |
|---|---|---|---|---|
| Waiting, a row (half of them come in: 0.2 a line) | 0.1 | 0.2 | 0.4 | 0.75 |
| Adding, a row | 0.05 | 0.1 | 0.2 | 0.37 |
| Number, a row | 0.1 | 0.1 | 0.1 | 0.1 |
| **Floor, AVX2, a row** | **0.25** | **0.4** | **0.7** | **1.25** |
| Price told to the trainer, AVX2 | 0.45 | 0.55 | 0.85 | 1.4 |
| The same, AVX-512 (Zen 5) | 0.35 | 0.45 | 0.65 | 1.1 |
| The same, NEON (a guess) | 0.2 | 0.25 | 0.4 | 0.7 |

| Fixed, an evaluation (AVX2) | Floor | Told |
|---|---|---|
| Boards turned to each side | 0.3 | |
| 2.5 men that left or came: lines, partners | 0.8 | |
| 2 squares filled or emptied: candidates and classes | 0.9 | |
| **All** | **2** | **4** |
| Rebuilds when a king crosses, for each active row | 0.02 | 0.02 |
| Columns of their own instead of the relations' (sums read and written) | 0.6 / 1.2 / 2.4 / 4.8 | |

Earlier paper prices for such inputs were 2 to 6 times too low, because loops of unpredictable length were left out; hence the margin.

## Ideas for the fixed cost, with guesses made before trying (1 January, 15:10 UTC)

What an evaluation looks at, counted over 60 positions from whole games (30,000 nodes each, 0.513 evaluations a node): 3.1 men that left or came (3.8 looks, as a third of them need one for each side), 2.4 squares filled or emptied,
about 3.7 pairs across them. First measured price of the mechanism: +12.9%, then +8.9% (Broadwell).

**The floor by cache lines, at best:** 3.8 x 2 lines of men, 2.4 of first men across a square, 4 of boards, for each pair found half a line of numbers and its rows. So 14 lines without any row. On Broadwell one costs 12 cycles from L2, 50 to 70 from L3; 1% is 120 cycles an
evaluation. With all of them in L2, half overlapped, and 350 instructions: 85 + 200 cycles and two wrong guesses of a branch, 40: **2.7%**. With every second line in L3: 4%.

| # | Idea | Guess | State |
|---|---|---|---|
| 1 | No branches on the lists; all partners of all men in one loop | 4 | done |
| 2 | Four lines across a square at once (AVX2) | 1 | done |
| 3 | Words read as they were written (store queue) | 2 | done |
| 4 | One look for both sides: pairs with their twins | 3 | done |
| 5 | Numbers requested before the relations are found, rows before the relations' sums are added | 2 | done |
| 6 | A pair's row and its twin's side by side, one number for both | 1 | done |
| 7 | Kinds of men that the list never pairs on a line are not looked up | 0.5 | done |
| 8 | The men of a move requested when it is made | 1 | |
| 9 | **Pairs without classes**: a chosen pair counts whatever stands between. Then nothing across a square changes: part 3 of the update is gone, and its rows | 3 | needs the trainer |
| 10 | A mask of one line a man (own kind groups, or only squares he can be in pairs with) | 0.5 | |
| 11 | Partners kept for each position and updated, not looked up | 0 | men that move have no kept mask; the others need none |
| 12 | From the relations' work: nearest men on lines are in the attack sets | 0.5 | only of sliders |
| 13 | AVX-512: 128 bytes of a man in one AND, hits by compress | 0.5 to 1 | |
| 14 | Fewer evaluations that start from far: 3.1 men is more than a move's 2.3 | 0.5 | |
| 15 | Rows of today's relations as pairs: two men that attack each other are one row, not two | 2 to 3, for the relations | needs training |

## Measured so far (1 January, 16:10 UTC)

Broadwell, AVX2, 60 positions from whole games, 30,000 nodes each, the same tree by replayed evaluations, one process, rows of zeros, 95%. `pairbench` in src/pairbench.rs, scripts in research/pair-engine.

| Version | No row in use | 2.1 rows changed, 64 columns (20,000 pairs) | 20 rows, 64 columns |
|---|---|---|---|
| first | +12.9 [11.5, 14.7] | +24.4 (random list, no twins) | +50.5 |
| no hard branches, words read as written | +8.9 [7.5, 10.4] | +18.1 [16.4, 19.6] | |
| twins at once | +8.6 [7.5, 9.5] | +16.4 [15.0, 17.5] | |
| numbers early, tables in one huge page | +9.2 [8.5, 9.8] | +17.9 [17.1, 18.7]; **without classes +15.2 [14.6, 15.9]** (5.8 rows changed) | +40.2 [39.3, 41.1] |
| rows added one by one, lines by square, no second function | not timed | | |

- **Without classes the fixed cost is +5.8 [5.1, 6.5] instead of +9.2.**
- Columns (first version, 21.3 rows changed): 64, 128, 256, 512 cost +50, +57, +62, +73.
- **No gain:** requesting a move's men when it is made (17.5 against 17.9), the tables in one huge page, 300 instructions fewer in the version before the last (9.3 against 8.6). So neither instructions alone nor any single table explains the cost; the server runs about 0.9 instructions a cycle in the whole search.
- Checks: equal to a rebuild from nothing on ARM, AVX2 and AVX-512 (random boards, lists of 1 to all 883,584 ids, all widths, without classes) up to the version in one huge page; the version after it on ARM only. Row numbers equal to the trainer's on 2,000 positions for five lists, last checked when a pair and its twin got one number.

### One row for two relations that come and go together (branch `relations-once-0101`)

- 12.72 relation rows an evaluation today, 11.29 with one row: 11% fewer, on the same 60 positions.
- No training needed: with all rows in units of 2 the sums fit 8 bits. Loss of the shipped net: val-g19 0.018481 to 0.018486, val-g13 0.017958 to 0.017959. Cut off at 127 instead: 0.018504, 0.017979.
- **Time on AVX2: -0.3 [-0.9, +0.6]%, so no gain shown**, against 1.5 to 1.8 expected. That form had no doubling yet, and left the second relation out only when rows are numbered. Not timed with AVX-512 or on ARM.

## Pairs without classes (evening, 18:45 to 20:00 UTC)

The nets settled it: without classes nothing is lost at 256 columns (`net-pairs-0101`). Everything about classes, lines and blockers is gone from the code (it is in the history up to 5961bc41).
What an update does now (`src/rel/chosen.rs`):

1. The twelve boards in three registers. Men that came are taken off one by one, men that left put back: each time the AND with the man's block gives his partners. A pair of two that both moved counts once by itself.
2. **No table of row numbers.** Each pair has an owner, and his rows lie in the order of their other men: a row is found from his block, which is near. White's and black's row lie side by side. This takes four copies of the rows.
3. Nothing is kept for each position.

**Time a node, 95%** (rows of zeros, the same tree, 60 game positions, 21 rounds, three processes at once):

| List | Rows changed an evaluation, both sides | AVX2, Broadwell | AVX-512, Zen 5 |
|---|---|---|---|
| a copy of the base | | -0.4 [-1.1, +0.3] | +0.2 [-0.4, +0.9] |
| one pair | 0 | **+3.8 [3.0, 4.6]** | **+4.0 [3.5, 4.8]** |
| 19,522 pairs, 64 columns | 5.8 | **+9.1 [8.3, 9.7]** | **+10.8 [10.2, 11.4]** |
| 97,000 pairs, 64 columns | 25.2 | +19.4 [18.5, 20.1] | +21.7 [20.9, 22.6] |
| 19,522 pairs, 128 columns | 5.8 | +10.9 [10.1, 11.6] | +11.8 [11.2, 12.5] |
| 19,522 pairs, 512 columns | 5.8 | +15.9 [15.0, 16.7] | +16.1 [15.3, 16.9] |

By version, AVX2 / AVX-512, one pair and 19,522 pairs on 64 columns: 4.5 and 11.3 / 3.7 and 13.4; 4.1 and 11.7 / 4.6 and 15.2; 4.1 and 10.1 / 4.2 and 11.7; 3.8 and 9.1 / 4.0 and 10.8.
The ranges cover one build and one run. Another agent saw one unchanged build differ by 4 points between two days' runs on this server, so steps of a point between versions are not proven.

**Price for choosing, 64 columns, from these points:** about 6% + 0.55% a changed row, from 5 rows on; below that about 4% + 0.9 to 1.2% a row. The lists are random: a trained list should have more of its rows near.

**A fault, found and mended.** The versions of 19:08 and 19:13 UTC gave a pair of two men of one kind and colour the row of another pair. The engine's test did not see it, because its definition used the same function to number rows; the comparison with the trainer's own numbers did.
Now the test looks each row up by the pair's id, and fails if the mending is taken out. The timings above are of the faulty version: the same rows in number, other places, and one sign extension less.
Checked after the mending: all tests on ARM; trainer's rows (`--ap-flat`) on 2,000 positions for three lists. **Not yet run after it:** AVX2 and AVX-512 tests (they passed before it, with the weaker definition).

**What stalls** (counters, Zen 5): with one pair 346 instructions more (baseline 8,970 an evaluation), no more wrong branches. A quarter of the function's time is the first load of a moving man's block. With 5.8 rows: 692 instructions, 2.4 wrong branches and about 2 lines from L3, which are slow there (70 ns).
Time for games does not fall with longer searches (400,000 nodes a position: the same).

## Where to go on

1. Tests with AVX2 and AVX-512 after the mending; timing of that version once.
2. Time the real lists of `net-pairs-0101` (2.5, 5, 10 and 20 changed rows): only they show how near the rows are.
3. The fixed cost, 3.8 to 4.0% against a floor of about 2.5%: the first line of a moving man's block requested when the move is made (gained nothing with the older form); the function inlined, as it takes ten arguments; AVX-512 form of the AND and OR.
4. Each row: one loop in place of two (partners, then rows), which saves a wrong branch and an item written and read.
5. The net file: ids and rows behind the relations' (`3 * pair_id`, little-endian u32, rising, twins together), and the 16-bit room of the shared columns. Not begun; today lists come from files, in measuring builds only.
6. `relations-once-0101`: no gain shown in any run on AVX2 (three runs: -0.1, -0.3, -0.3, each ±0.7 to 1) or with AVX-512 on another server (-0.1 ± 0.7, but there the code does not leave the second relation out, so that says nothing). To close it cleanly: AVX-512 list, then one timing on Zen 5 and ARM. **Until then that branch is wrong on AVX-512.**
