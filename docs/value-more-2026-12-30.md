# How much more is in the net's value at stand pat and reverse futility? (30 December 2026)

Research branch, never merged. Follows `net-gain-2026-12-29.md` (its branch): all of the newest net's +58 comes through these two places.

# Rules, written before any result
## 1. Ceiling
`src/aid.rs`: at stand pat (quiescence) and at reverse futility nodes with razoring (null window, depth up to 7) the value the rule reads, and returns, is replaced by the score of a separate search of 200 nodes with its own hash table, histories and
correction. Its nodes are not counted. Everything else (null move, futility, `improving`, ProbCut, correction learning, the raw value in the hash table) keeps today's value. 10,000 counted nodes a move against the same binary with it off, UHO openings, all arms on the same openings, rounds of 100 games an arm.

| arm | what |
|---|---|
| `full` | both places |
| `q`, `r` | stand pat alone; reverse futility and razoring alone |
| `net` | both, moved only 7% of the way: that takes 13.5% off the squared distance to the better value, as much as the newest net took off its error; the known size of a real net |
| `near`, `far` | both, only values within 50 centipawns of the cutting threshold; only those further away |
| `quiet`, `tact` | both, only where the mover has no sound capture; only where it has |
| `false`, `missed` | both, only where today's value cuts and the better does not; only the reverse |
| `swap` | the difference of an unrelated node (control), 100 games |

- **The instrument works** if `full` is at least +60 with its lower end above zero and `swap` loses.
- **A half holds the gain** if its arm is at least two thirds of `full` and at least 30 above its other half (by shared openings, lower end above zero). Otherwise the gain is spread, and a rule aimed at one half is not proposed on this ground.
- A 200-node search sees tactics and buys depth: the ceilings are upper values; only `net` is to scale.
- At least 400 games an arm; more only where a half is within its error of the bar.

**Changed 22:20 UTC, before any result** (10 games of the first arm were finished and thrown away unread but for the pace): a game took over two minutes a core on the shared server. Now 5,000 counted nodes a move and helper searches of 100 nodes (squared error against the outside engines 98; 200 nodes 85, 5,000 nodes 31,
quiescence 165, static 613). At least 300 games an arm. `net` at 7% takes 16% off the static error, a little more than the newest net did (13%).

**Added 23:10 UTC, after `full` (+135 +-43) and `net` (+38 +-47), 100 games each, and after the log had been read, before any other arm:** two arms so that the four split `full` completely: `score`, both values cut and only the score handed back is better; `under`, neither cuts.
Reason: the log shows that a score handed back by a cut lies 144 (stand pat) and 186 centipawns (reverse futility) under the truth, because the mover's capture is not in it. If `score` alone is at least +40 with its lower end above zero, a cheap correction of the handed-back score is built.

## 2 and 4. What foretells the error; better corrections
A log of these nodes from searches of 100,000 nodes by the new net (the positions of the study), with everything the engine knows there: hash entry, the five correction entries, sixteen shadow tables that learn the same way but are never used
(larger tables; keys: move two plies back, last two moves, threatened pieces, material, pawns with kings, the exact position; learning from captures too; learning from quiescence), the values and residuals of the ancestors at the last iteration, the residual of the last sibling, threats, king, pieces, clock.
Truth: a fresh search of 5,000 nodes; checked against the outside engines' values of the study. Split by opening: fitted on half, read on the other half, both ways.
- **A correction is worth building** if it takes at least 2.0% off the squared error (in expected score) that is left after today's correction and hash bound, at both places together, lower end above 1%. The exchange rate: 13.4% was worth 56 Elo, so 2% about 8 at 100,000 nodes, before its cost.
- **A margin is worth building** only if at an equal number of cuts it lowers the cost of wrong cuts by at least 10% (earlier: `one risk number` got 3.8% more cuts at equal errors, needed 8%; margins by uncertainty 0 to +3 Elo).
- Control: the same with the added columns shuffled between nodes must give 0.

## 3. A measure for the next net
A candidate must beat the validation loss on the study's 30 pairs plus `captures-s1`, whole families left out, by at least 3 Elo of scatter, and give `captures-s1` the right sign without having seen it. If not: none is proposed.

**The candidate, fixed at 22:25 UTC before any net was measured with it.** Seen first: against the outside engines the static value has a squared error of 613 at the study's tree nodes, the quiescence value 165, a 200-node search 85: nearly three quarters of the
static error there is captures that quiescence settles by itself. So M1 to M3 mostly graded what the search does not need. New: **A**, the cost of the wrong side of beta (as in M2) of the answer quiescence really gives, the static value where it is at or over beta, else the quiescence
value with empty tables; same frozen nodes, one scale a net from its quiescence values. Described only: the squared error of the quiescence value (E), its cost (C). `captures-s1` is predicted from a line that never saw it.

## The change built, and its match, fixed 31 December 01:00 UTC before its first game
`QsCutMargin` on `value-qscut-1230`: at reverse futility nodes the value does not cut, quiescence is asked whether a capture lifts the node over beta by 100. From the log: 24% of those nodes pass, 2.1% of them wrongly, against 2.0% for today's cuts. But it saves **no nodes to depth 11** (+0.1 +-5.6% from depth 2 on, +5.4 +-5.9% with depth 1).
So one match only, margin 100 from depth 2 on: 2,000 games at 25,000 nodes; closed if the point is below +5 or the lower end below zero (instead of the 6,000 planned below: a change that saves nothing does not deserve them).

## Games for what is built
At most two changes, off by default. 25,000 nodes a move, 6,000 games: supported if at least +5 with the lower end above zero. Then 100,000 nodes, 2,000 games, as a check of the sign only. Nothing here accepts a change; that stays with the usual tests.
