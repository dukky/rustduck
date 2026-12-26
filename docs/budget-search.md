# Search by a budget shared out by probability (26 December 2026)

Branch `budget-search-1226`. Design and marks below were written before any data was collected or game played.

## Design

Today a late move is first judged by four separate rules (move count, futility, exchange value of quiets and of losing
captures) and, if it survives, loses a sum of hand-made reduction terms. Here one number does both jobs:

1. `bits` = -log2 of the probability that the move, searched to full depth, beats alpha. A logistic model with a few
   integer weights, fitted on our own trees. Applies to quiets and captures alike, at every node not in check, from the second move on.
2. `cost` = Base + Slope * bits (in 1/1024 ply, never negative). The child gets depth - 1 - cost.
3. If that is less than -Skip, the move is not searched. Nothing else throws moves away: the four rules are off.
4. A reduced move that beats alpha is searched again at full depth, as now.

Rules for whole nodes (reverse futility, razoring, null move, ProbCut, internal reduction, singular search) stay.
For a move that is unlikely, log odds and log probability are nearly the same, so the cost is close to a sum of terms. That is the
honest limit of the idea: the novelty is in where the weights come from, that captures and pruning share them, and in the inputs.

Earlier work: searching by the probability of a line is published (realization probability search; RankCut); the ideas are used, no code or constants.

## Data

A forked copy of the engine searches the sampled move at full depth from the same tables, so the running search is not touched. Moves are sampled
at random BEFORE any rule sees them, so moves main never searches are in the log. Judged on positions from other openings than those fitted.

## Marks (fixed 26 Dec before any run)

- All against main at the same commit, UHO openings, Hash 32, 100,000 nodes a move, 95% ranges.
- **First look:** the fitted model with Base, Slope and Skip chosen only so that nodes to equal depth match main's. 1,000 games. This is information, not a verdict,
  except: below -60 after also trying one tighter and one looser setting = dead at once.
- **Tuning by games:** at most 12 values, one tune (about 15,000 to 20,000 games at 25,000 nodes), then the scale values again at 100,000.
- **Verdict:** the tuned version, one setting named beforehand, 4,000 fresh games at 100,000 nodes (about +-6).
  **Dead** if the estimate is below 0. **Alive** if it is +10 or more. Between 0 and +10: not proven, one timed match decides (needs > 0 there), no second tune.
- Stop a verdict match early only for a loss: upper end of the range below 0 after 2,000 games.
- **Time cost:** more than 3% fewer nodes a second than main must be paid for in the timed match.
- Every setting that is played gets listed, winners and losers.

## Second question, registered 26 Dec 11:33 UTC, before any game with it: sparing the surest moves

Separate from the bet above; its marks do not change. All rules stay as on main; a quiet that would be reduced is searched at full depth if the model gives it
fewer than 3.5 bits (p above about 9%). On held-out openings that is 0.3% of the reduced quiets, holds 24% of those that beat alpha (172 seen), with 3.2 false alarms for each,
for an estimated +4% on the cost of reduced quiets. Free perfect knowledge of the same moves is worth +62.8 [+49.9, +75.9] at 50,000 nodes (other branch), so +5 to +10 is possible.

- One setting (`Budget=4`, 3.5 bits), 3,000 games at 100,000 nodes against main. Below 0: dead. +4 or more: a timed match. In between: 3,000 more games, then the same two lines at 0 and +4.

## First look, 26 Dec 12:28 UTC

-47.9 [-60.1, -35.7], 1,000 games at 100,000 nodes, whole replacement at main's nodes to equal depth. Not below -60, so the tune goes ahead as planned.

## Third question, registered 26 Dec 12:29 UTC, before any game at 100,000 nodes: only the skipping

The probability decides what is not searched; reductions stay as on main (`Budget=3`, line 4800 + 1450 a ply, as fitted to main's own share of skipped moves). At 25,000 nodes it was level,
-8 +-20. In the log it loses fewer good moves at the same share skipped: 22% against 29% at depth 1, 12% against 15% at depth 2, 7% against 11% at depth 3.

- 3,000 games at 100,000 nodes. Below 0: dead. +4 or more: a timed match. In between: not worth a second round, because it also costs time per node.

## Closed, 26 Dec 12:31 UTC: the whole replacement

**Closed at -47.9 [-60.1, -35.7]; its tune was skipped by decision of the coordinator, so this is an untuned result**, not a failed tune. Reason: a tune would have to find about 50 Elo, and
a flat reduction that ignores the probability did as well (-10 +-17) as the reductions set by it (-17 and -21, each +-17).

## Third question, how it is played and read (26 Dec 12:31 UTC, its score not looked at yet)

- 3,000 games in all, fixed split: the first 1,400 on canada, 1,600 on nuremberg (after the sparing test) with other openings. Same commit on both; node counts identical on both
  (bench 146525 off, 116961 on; one depth 16 search). Read once, when both parts are complete.
- **Closes it:** an estimate below +4. (Below 0 dead; 0 to +4 not worth its time per node.)
- **Earns more:** +4 or above. Then, in this order: measure the time per node and make it cheap (it must cost less than 3%), one tune of the skipping line only (at most 4 values), one timed match.

## Second question, result (26 Dec 13:18 UTC): dead

Sparing the surest moves: **-2.2 [-8.8, +4.4]**, 3,000 games at 100,000 nodes (W703 D1575 L722). Below 0, closed by its mark. It fits the other branch's oracle that knows 35% of these moves
and never raises a false alarm: only +10.4 [-1.5, +22.3].
