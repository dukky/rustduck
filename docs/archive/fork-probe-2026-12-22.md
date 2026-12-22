# Reduced quiets at a fork, 22 December 2026 (closed: calibration failed)

## Rules fixed before the data

- *Sample:* reduced quiets at remaining depth 6-14 (depth 4-5 at a quarter of the rate), from one middlegame per UHO
  line, 500k nodes, Hash 32. Games with `g % 3 == 0` are held out.
- *Arms from the same state:* one ply less reduction, as is, one and two plies more, each with the normal re-search.
- *Confirmed reply:* the move beats alpha at full depth and again one ply deeper. An arm *misses* it when its final score
  is at or below alpha.
- *Price:* confirmed replies lost per million nodes saved (or won per million spent), bootstrap over games.
- *Calibration:* the rejected `lmr-all-late-8` (-15.9 Elo) and `cut-fail-1024` (-11.3) must cost more replies per node
  saved than a uniform extra ply (95% interval of the ratio above 1), directly or weighted by how often a flip reaches
  the root. Otherwise the measurement is blind to this kind of loss and is not used alone to nominate anything.
- *Signal:* chosen on development games only, tested once on held-out games against the uniform change of equal cost.

## Amendment, 09:15 UTC, after a look at 156 development games of the first run

- By plain reply count the rejected policies look *cheaper* than a uniform ply (late-8 ratio 0.32 [0.00, 0.75], late-4
  0.34 [0.14, 0.65]; cut-fail had no events). The count alone is blind to the known losers.
- The "node ended low" weight is invalid for more reduction: the node's result is only seen with the reply found.
- *Second run (new games, from 1000), rule fixed before its data:* take only confirmed replies, at four times the rate;
  whenever an arm changes the outcome, run that arm and the unchanged search on to the end of the root iteration. Root
  damage = min(|difference in root score|, 50 cp). Node costs come from the first run. Calibration passes if late-8 or
  late-4 does more root damage per node saved than a uniform extra ply, with the 95% interval of the ratio above 1.
  There is no third weighting: if this fails, the measurement is reported as blind.

## Result: the calibration failed, closed

Costs from 387 games (131,541 sampled reductions), damage from 9,044 other games (62,976 confirmed replies). Ratio =
root damage per node saved (or won per node spent), against a uniform one-ply change in the same direction.

| Policy | Known result | All games | Held out |
| --- | --- | --- | --- |
| late-8, two plies more | -15.9 Elo | 0.43 [0.37, 0.51] | 0.36 [0.25, 0.52] |
| late-4, two plies more | -15.6 Elo | 0.43 [0.36, 0.50] | 0.41 [0.26, 0.58] |
| undo the cut-node term, one ply less | term is on main | 1.72 [1.49, 2.01] | 1.48 [1.17, 1.84] |
| undo the child-eval term, one ply more | term is on main | 1.14 [1.01, 1.29] | 1.07 [0.84, 1.42] |

The rule asked for a late-8 or late-4 ratio above 1. Both are far below it, so the replays rate two known losers as the
*best* trades on the list, and would argue for removing a term main keeps. `cut-fail` saved almost no nodes in the sample
(16 events), so its ratio means nothing.

**Blind spot.** Replaying one reduction at a time, scored by root change per node, cannot see why these policies lose.
Untested guesses: a policy acts on every node of a line at once, so its misses compound; and its effect on later
iterations, histories and the TT is cut off at the end of the root iteration. Do not nominate or rank reduction changes
from this kind of data; games decide. No signal search or reallocation test was run, because the rule stopped it.

Limits: 500k-node searches, Hash 32, our own search as the judge, no games played. The late-8 and late-4 results were
measured on the 18 Dec engine; the replays apply those rules to today's main.
