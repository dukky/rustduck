# Histories that learn from the error of their sum: a killing test (31 December 2026)

Research branch `bet-histsum-1231`, never merged. The idea is number 2 of `outside-instant-2026-12-31.md` (its branch): we rank quiet moves by the sum of two history tables, but teach each table alone.
Processors train the same kind of tables together, by the error of the sum.

# Answer (31 December, 15:20 UTC)

**Closed: teaching by the error of the sum is not what helps.** The best rule clears all three numbers, but so does, on the first two, the control whose errors belong to other moves, and by the rules it must not.
Today's rule with the step doubled and the quiets ranked by the plain sum does as well in the search. No clean branch was made, no games were played.

| 700 held-out games; 1,000 live games | first-move cut rate among quiets, points | nodes to depth 13 | quality at 25,000 nodes, Elo |
|---|---|---|---|
| **bar** | **+1.0** | **−3.0%** | **point ≥ 0** |
| today | 66.82 | 0 | 0 |
| `joint3`, r 2 (the best) | +1.93 [+1.80, +2.08] | −5.9% [−7.7, −4.1] | +16 [−27, +61] |
| `joint`, r 2 | +1.36 [+1.26, +1.47] | −5.6% [−7.2, −3.9] | – |
| `own3`, r 2 (each table alone) | +1.50 [+1.38, +1.62] | −6.1% [−7.9, −4.3] | – |
| `margin`, r 1, θ 0.5 (the processors' rule) | −0.05 [−0.16, +0.06] | −3.9% [−5.7, −2.0] | – |
| **`shuffled`, r 2 (control)** | **+1.41 [+1.27, +1.56]** | **−9.5% [−11.3, −7.7]** | −7 [−51, +38] |
| `sum` (control: today's teaching, ranked by the sum) | −0.02 [−0.03, −0.00] | −4.1% [−5.9, −2.4] | +16 [−25, +59] |
| planted | +1.12, computed +1.12 | – | – |

Added after these were read, to explain them (they decide nothing), on the 300 tuning games and the live games:

| | cut rate | nodes to depth 13 | quality, Elo |
|---|---|---|---|
| today's rule, r 2, today's reading | +1.12 [+1.00, +1.26] | −2.5% [−4.3, −0.7] | – |
| today's rule, r 2, ranked by the sum | +1.10 [+0.98, +1.24] | −6.6% [−8.3, −4.8] | +21 [−20, +66] |
| the same, r 3 | +1.65 [+1.49, +1.82] | – | – |
| `joint`, r 2; r 3 | +1.48; +2.09 | – | – |

**What the numbers say**
- **Most of the gain is the step.** At today's step `joint` gains 0.28 and `shuffled` 0.36 (tuning games). At twice the step every rule gains over a point, today's too.
- What joint teaching adds at an equal step is about 0.4 points (`joint` over today's rule 0.38, `joint3` over `own3` 0.43), under the bar, and the sum of another move gives as much.
- The third table (our own move before) adds 0.4 to 0.6, less than the bar.
- **Fewer nodes to a depth is no proof of better order here.** `sum` orders as well as today, not better, and still saves 4%: it changes which late quiets are reduced one ply less. The control with foreign errors saves most.
  So bar 2 was a poor bar for a change that also feeds the reductions.
- The quality measure could not separate anything: ±43 Elo, not the ±30 expected.

**Ceiling, seen again:** the first quiet cuts at 67% of these nodes, and one of the first three at 89.5%. There is room, but it asks for knowledge the tables do not have.

**What is left, and small:** the size of the step and the reading by the sum are ordinary tuning numbers. A 1.45 times larger bonus was level at long time control (+0.2 [−3.3, +3.7], 5 December).
Reading by the sum, with its own threshold for the reduction, was not tried in games; it could be one switch in the next tune. My guess is 0 to +2 Elo, 10% for +3. For joint teaching itself: 3%.

**Faults of this test**
- The best r was at the edge of the grid (2), so larger steps would show larger offline gains still.
- The rules lacked today's rule with a doubled step as a control; it was added afterwards.
- The threshold was found in steps of 256 and counts of exactly zero fell into the step above zero. So for `sum`, `own3` and `margin` (threshold 0) fewer late quiets than today got the smaller reduction, for `joint` and `joint3` at least as many.
- Four of the 1,000 live games were seen for `joint` while the tool was tried (nodes +31% [0, +71]); nothing was changed for it.
- A first trial of the tool (3 tuning games) had a fault: quiets left over from a quiescence node were taken for the node's own. Repaired before the main run.

Server: plumstead 12:33 to 15:10 UTC, worker running again. Tools and raw tables: `research/history-sum-1231/`, `src/hsum.rs`. With the study off, or learning beside the search, the bench is main's (109426).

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
