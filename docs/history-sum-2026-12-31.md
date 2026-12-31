# Histories that learn from the error of their sum: a killing test (31 December 2026)

Research branch `bet-histsum-1231`, never merged. The idea is number 2 of `outside-instant-2026-12-31.md` (its branch): we rank quiet moves by the sum of two history tables, but teach each table alone.
Processors train the same kind of tables together, by the error of the sum.

# Rules, written before any result (31 December)

## 1. What it could gain at most
Known before (all measured by us):

| what | nodes to a fixed depth | Elo at 76 a doubling |
|---|---|---|
| every move in perfect order (November engine, 962 positions) | −27.5% | 35 |
| the best quiet first among the quiets, in front of killers | −12.8% | **15** |
| the same, right at 60% of the nodes and wrong at the rest | −2.3% | 2.5 |
| perfect only among the quiets that no table favours | −3.2% | 3.5 |
| nodes without a hash move in perfect order (December) | −4% | 4.5 |

- Today 81% (1 ply left) to 98% (13 or more) of the expected cut nodes are cut by the first move, and the cutting move is among the first three at 96 to 99%.
- 38 to 45% of the late cuts come from killers and the counter move, which stand in front whatever the tables say. So the tables decide perhaps half of the 15 Elo.
- **3% fewer nodes, the bar below, is 3.3 Elo.** It asks for a quarter of what a perfect order of quiets gives. The ceiling is above 3, so the test goes on, but what it can realistically give is 0 to 3.
- The sum also decides which late quiets are reduced one ply less, so the live test, not the ordering, has the last word.

## 2. The rules tried (four, no more)
Tables hold numbers up to M = 16,384; b is today's bonus for the depth, + for the move that cut, − for the quiets that failed before it.
Today: each table h ← h ± b − h·b/M.

| rule | update | tables |
|---|---|---|
| `joint` | each h ← h ± rb − S·rb/2M, S the sum: the step is the error of the sum | main, last move |
| `joint3` | the same | and our own move before it |
| `margin` | each h ← h ± rb, only while the sum is on the wrong side or right by less than θ·2M (the processors' rule) | main, last move |
| `own3` | today's rule, a third table read in the sum | as `joint3` |

- Free numbers, chosen on the tuning games only: r of 0.5, 1, 2; for `margin` r of 0.5, 1 and θ of 0.25, 0.5.
- These sets rank by the sum alone. Today ranks quiets that no table favours by the main table alone.

**Controls:** `today` must agree with the search's own choice; `sum`: today's learning, ranked by the sum alone (shows what the reading does without the teaching);
`shuffled`: `joint` with the sum taken from the previous lesson of the same sign, so the errors have the right distribution and belong to other moves. It must not pass.
**Planted effect:** at a quarter of the sampled nodes the first three quiets of `today` are all tried. A set that is told the answer at a fifth of those nodes must be seen with the size computed from them.

## 3. Shadow test
- The search plays exactly as main (the bench count must not change) while all sets learn beside it.
- **The truth of each choice.** The move that cut is known only for the order that was searched, so comparing ranks favours that order. Instead, at sampled null-window nodes, when the first quiet is due, the process is copied (`fork`):
  for each different quiet that some set would try first, one copy searches it to the full depth against the same bound and reports whether it cuts. The search itself goes on untouched.
- **First-move cut rate among quiets** = share of nodes at which a set's first quiet cuts, over the nodes where the search found a cutting quiet or any set's choice cuts. The same nodes for every set. Sampled more at deeper nodes and weighted back.
- **Positions:** games of our own engine from the UHO book, one a book line. Four successive turns of one side from a random point, 100,000 nodes each, tables kept from turn to turn as in a game, Hash 16.
  Tuning: 300 lines. Read once on 700 others. Intervals by game.
- **Bar 1: at least +1.0 point over `today`, lower end above zero.** `shuffled` must stay under it. If no rule passes, the idea is closed.

## 4. Live test
The best rule by the held-out shadow test, and `shuffled`, drive the search: order and the smaller reduction of favoured quiets. The threshold of that reduction is set, on the tuning games, so that the same share of late quiets gets it as today.
Another 1,000 book lines, never used before, four turns each.
- **Bar 2: at least 3.0% fewer nodes to depth 13, lower end above zero.**
- **Bar 3, move quality at equal nodes:** 25,000 nodes a move; where the moves differ, both are valued by an outside engine at 300,000 nodes after the move. This measure is coarse (about ±30 Elo here), so it can only stop: closed if the interval lies below zero, and the point must be at least zero to go on.
- If bar 1 fails, the best rule still gets the node count once, as a description. It cannot reopen the idea.

All three: a clean branch, option off by default, for an independent review. No games here.
