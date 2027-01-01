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
