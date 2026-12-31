# Bet 3: a challenger that looks for blind spots (31 December 2026)

Status: rules only, no result yet.

---
# Rules, written before any result

**Idea** (`search-and-next-leap-2026-12-31.md`): a second player steers, among moves that are nearly as good as its best, towards positions where a frozen Rustduck changes its mind after more work. Confirmed traps and matched safe alternatives become training data.

**Frozen engine F:** main `e001fd56`, one thread, 8 MB of hash, tables cleared before every search. Expected score from our score with scale 142, from the judges' with 82 and 88 (`bet-mistakes-1231`).

**A mistake.** F looks 5,000 nodes (what our own training games use) and picks move m.
- *Check* (paid from the budget): F looks 50,000 nodes; if it now wants another move b, it looks 25,000 nodes after each of the two. *Flagged*: m loses 5 hundredths of a point or more.
- *Confirmed* (not paid; an instrument): two outside engines, 200,000 nodes each after m and after b; their mean loss is 5 hundredths or more. The judges look at a random sample of the flagged ones of every arm.
- Only positions F scores between 5 and 95% expected, 8 pieces or more, more than one legal move.
- *Distinct*: the same wrong move and the same better move within the same game and 8 plies, or among sister positions, count once.

**Arms.** Every candidate position costs F's 5,000 nodes. All nodes for playing, steering, looking and checking are charged.

| arm | where candidates come from |
|---|---|
| R | F against itself from 8 or 9 random plies: every position |
| G | positions with Rustduck to move from its own rating games, drawn at random (the games are free) |
| R+, G+ | the same, but only candidates with a high *forecast* are checked (sampling by disagreement) |
| C+ | challenger: at its turn 100 nodes on every legal move, the best five within 4 hundredths get F's 5,000 nodes each (all five are candidates); it plays the one with the highest forecast; F answers with its 5,000-node move |
| C0+ | control: as C+, but one of the five at random |
| O | ceiling and planted effect: the challenger is told free of charge which of the five holds F's largest checked mistake, and goes there; only that position is charged |

*Forecast*: a small model of the 5,000-node search's own signs (swing of the score and changes of the move between iterations, depth, closeness, material, captures), fitted on a pilot to foretell "flagged", then frozen, the same for all arms. So C+ must beat not only ordinary play but ordinary play with the same filter: steering must add something to picking.
The pilot also fixes: each arm's own best filter threshold, and whether the challenger starts from random openings or from game positions (a few turns, then a new start). The measured run uses new seeds and other games. Rating games whose opening line falls in the 40% set aside by `bet-mistakes-1231` are used by no arm.

**Question 1, bar.** Distinct confirmed mistakes per million nodes: C+ at least **1.5 times** the best of R, G, R+, G+, lower end of the 95% interval (by game) above 1.
- Controls: C0+ shows what steering itself does; two random halves of R must give a ratio whose interval holds 1; O must be at least 1.5 times R in mistakes per candidate, else steering has no room and the idea is closed at once, or, if the judges do not confirm O's mistakes, the instrument is broken.

**Question 2, bar.** Reference: mistakes confirmed the same way in arm G (own rating games). Cells: material (4) x closeness (3) x captures on offer (2), as in the study.
- *Useful yield* = yield times the effective share left after weighting C+'s mistakes to the cells of the games' mistakes. Must still be at least **1.25 times** the best rival's (treated the same way), lower end above 1.
- A classifier on 115 written concepts, folds by game, must not tell C+'s mistakes from G's with an area above **0.70** (R against G beside it).
- Reported: the share still made at 250,000 nodes, against the same share in G; the share where F's static value after one of the two moves is itself wrong; the same comparison with the 737 judged mistakes at 250,000 nodes.

**If 1 or 2 fails: stop and report.**

**Question 3 (provisional; settled and committed before it runs).** A correction on the frozen net's 1,024 inner numbers (ridge, and a tiny net), fitted on challenger traps plus matched safe alternatives, against the same number and total cost of positions from ordinary self-play and from R+. Tested against the judges on untouched rating-game positions: at least **5% less squared error** than the ordinary set, lower end above 0, and no loss on ordinary quiet positions.
Needed besides: a planted error that the challenger set shows and the ordinary set hardly does must be learned; shuffled labels must teach nothing; and the ordinary set at four times the cost, to see how much any data can move this instrument. If that moves it by less than 5%, the bar cannot be met by anything and the answer is "inconclusive" for games, not "closed".

**Machine.** One small server, at most 8 hours with its match worker stopped, restarted by a trap.

**Added 20:30 UTC, after the raw counts of the first pilot (F's own check only: flagged 11.1% of candidates in R, 9.7% in G, 11.3% in C0, 17.2% in O) and before any challenger, judge or filtered result:**
- *Three verdicts.* PASS: the bar is met. CLOSED: the upper end lies below a useful effect (ratio 1.1 in question 1) and the controls show the instrument sees. MARGINAL: between; the study goes on to the next step, because whether the found mistakes teach matters more than how many there are.
- *A wide challenger*, Cw: ten moves within 8 hundredths instead of five within 4. The pilot chooses among it, Cr (random openings) and Cg (four turns from a game position); only the chosen one is measured. At most 14 hours of the server in all.
