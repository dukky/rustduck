# Which relations between pieces does the net miss? (29 December 2026)

Rules, written before any judged position of the full sample was looked at (only a 31,000-position pilot had been).

## Data
- Positions the search really asked the net about (evaluation neither in the hash entry nor known from before), from 10,800 games of our engine from UHO lines;
  one ply in eight searched with 60,000 nodes, one evaluation in 8,192 kept. Quiescence included. Positions in check are absent: the net is never asked there.
- Truth: PlentyChess 8.0.0 and Obsidian 16.0 as black boxes, 50,000 nodes each. Measuring only; no net of ours is trained on it.
- **Set aside: a quarter of the opening groups** (2,662 of 10,800 games). A group is all games whose book positions have the same pawns, so repeated lines and close relatives stay together.
  Positions that also occur in a development game are dropped from it.

## Method
- Target: truth minus the net's value in expected points, static and after quiescence, any recalibration by value and phase being free. Ridge regression over the relations of both sides.
- Judges' scales: fitted to game results on searched game positions of development games. The pilot used positions near the node's alpha bound (called the root score by mistake); both are reported.
- Development: five folds by opening group. Fold 0 picks each regularisation and is not counted.
- Second target: errors near the node's bound (within 60 cp), and the cost of values on the wrong side of it.
- **Then the shortlist is frozen (at most five families and one joint set, with their regularisation) and measured once on the set-aside games, for each judge apart.** Only those numbers count for the bars.
- Checks: attack inputs must come out at or near the top on the 1.1 net; a shuffled family must give nothing; a planted effect must be found.

## Bars
A family goes on if on the set-aside games it explains at least 3% of the new net's residual variance after quiescence beyond what the net has, or at least a third of what
attack inputs explain on the 1.1 net by the same method, at an estimated cost under 10% of speed. The pawn-and-king net: the same, with a 90% hit rate in a table that fits level 2 cache.
Known from the pilot: after quiescence the new net leaves only about 3% less error than 1.1 in all, so the first bar is as high as everything attack inputs brought.

## Log
- **First check on 1.1: failed** (95,000 development positions counted, after quiescence, one fixed value a relation). Attacker-victim pairs came 11th of 28 with 0.59 ± 0.10%, and explained as much
  of the new net's error (0.57%), which has them. Shuffled -0.06 ± 0.03; of a planted 1% less than half was found.
- Why: relations were read at the start of the capture line while the value came from its end; and one fixed value a relation cannot say what a net does with a row, which counts through the slope of its output there.
- **Repair:** relations and values at the end of the line (`discover leaf`; under 1% lost), and weights multiplied by the net's own slope in its 64 largest directions (`discover jac`, checked to rounding): to first order
  what new rows would do in this net. Attack pairs on 1.1 rose to 2.0%, but a shuffled family to 0.5%, because any row shifts the net's constants.
- **Rule for the second check, written before it ran:** base = the constant and the piece-square rows through the same slopes. Passed if (1) an attack family (`atk`, `atkdef`, `attdef`, `chain`) is among the first three on 1.1 and `atk` itself in the upper quarter,
  (2) shuffled is within its interval of zero or below, (3) `atk` explains clearly less on the new net than on 1.1 (intervals apart).
- **Second check: failed** (114,852 development positions counted for 1.1, 114,868 for the new net; output tables on the server, `o/C2-old.txt`, `o/C2-new.txt`). Beyond the base, in % of the error left:

| Family | 1.1 | New net |
|---|---|---|
| two-move attacks | 0.82 ± 0.15 | 0.74 ± 0.15 |
| material and square colours | 0.55 ± 0.14 | 0.63 ± 0.09 |
| attackers and defenders of a piece | 0.50 ± 0.12 | 0.61 ± 0.12 |
| castling, en passant, clock | 0.45 ± 0.06 | 0.54 ± 0.06 |
| attacker-victim pairs (`atk`) | 0.23 ± 0.06 (7th of 26) | 0.28 ± 0.11 |
| pawns and kings, pairs | 0.07 ± 0.04 | 0.07 ± 0.04 |
| shuffled | -0.02 ± 0.03 | -0.05 ± 0.03 |

  (1) An attack family is third, but `atk` is just outside the upper quarter; (2) shuffled holds; (3) `atk` explains no less on the net that has it. The new net leaves 4.7% less error than 1.1
  (width differs too), of which the screen credits `atk` with 0.23. **The order above is therefore no guide to new inputs.** The set-aside games were never read.
- 29 Dec, afternoon: parked by the owner. Unfinished: judging (about 306,000 of 611,000), effect of sample size, ceiling of any added pawn-and-king term (`ceiling.py`, not yet run to a result),
  table hit rates in long searches, rows changed a move. Three games only: a pawns-and-kings table hit 88.6% with 4,096 entries, 90.1% with 8,192, 91.2% with 16,384.
- Not done: tree search over products (`boost.rs` compiles, never run on real data), our engine at 1M nodes and Lc0 scores as further views, planted effect with the repaired method.
- **30 Dec, pawn-and-king checks, written before they ran** (owner's word; fresh games 10,800 to 11,599, sampled with the engine as merged into this branch; about 45 minutes of judging; judges' scale 135 from 29 Dec).
  Hit rate: a direct-mapped table asked at every evaluation the net is really asked for, in games and in 3M-node searches. Bar: 90%, table within level 2 cache (1 MB on Zen 5, 256 KB on Broadwell). An entry is taken as 64 bytes
  (32 values of 16 bits, or 56 of 8 bits with a key), so 16,384 entries are 1 MB and 4,096 are 256 KB.
  Ceiling: `ceiling.py`, errors of the present net at the end of the capture line. Bar: 3% of the error. The other form of the bar (a third of attack inputs on 1.1) rests on the failed screen and is not used.
  The ceiling holds for a term added to the net's value; a net fed into the later layers could do more, which this does not measure.
- **Result, 30 Dec** (800 games; 46,514 positions, all judged twice). Table hits, % of evaluations asked for; mean of four batches, 95% by batch (three degrees of freedom):

| Entries (64 bytes each) | Games, 60,000-node searches | 40 searches of 3M nodes |
|---|---|---|
| 4,096 (256 KB) | 89.7 ± 0.4 | 87.4 ± 3.6 |
| 8,192 (512 KB) | 91.2 ± 0.4 | 89.2 ± 3.6 |
| 16,384 (1 MB) | 92.1 ± 0.4 | 90.9 ± 3.4 |

  With 1 MB of level 2 cache the bar is met in games and open in long searches; the whole cache would be the table's, and the net needs it too. With 256 KB it is missed.
  Ceiling: positions with the same pawns and kings from different openings share **1.6% [-1.1, 4.5]** of the error (840 pairs). **Open against the bar of 3%.** Pairs within a game are too few to use (206 at ten or more
  differing squares: 8.3% [-11, 34]). Lower bound from the first screen: pairs of pawns and kings with one fixed value each, 0.39 ± 0.07% of the new net's error.
  The 192,000 positions judged on 29 Dec would give many times the pairs without any new judging. Time cost of such a net was not measured.
- **Settling the ceiling, rule written before looking (30 Dec):** the same estimate on the 191,334 positions judged on 29 Dec (new net, end of the capture line, `o/Lnew.txt`), no new judging. All games count, the
  set-aside ones too: the screen they were kept for is closed and nothing is chosen here. The number that decides is the share of the error common to positions with the same pawns and kings from **different** openings,
  95% interval by bootstrap over opening groups, pairs weighted by both their groups. Upper end below 3%: closed. Lower end above 3%: the ceiling is passed. Between: open, with a recommendation.
- **Result: 1.70% [-0.53, 4.02]** of the error (191,334 positions, 3,196 opening groups, 14,973 pairs). **Between the two limits: by the rule the ceiling stays open.** 18 times the pairs of the run on fresh games narrowed the interval
  only a little: they come from few structures, and this interval also counts both groups of a pair. The calculation was done on the laptop from a copy, as madrid was playing matches.
- **Recommendation: do not build it.** Both samples put the most ANY added function of pawns and kings could remove at about 1.7%, little over half the bar, and a real net gets part of that; the hit rate reaches 90% only with a table
  as large as Zen 5's level 2 cache. What stays unknown: a net that feeds the later layers, and the time cost. Only a small training pair would answer the first; more judging would not.
