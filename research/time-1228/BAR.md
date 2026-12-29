Fixed before any trace was read (28 Dec ~23:30 UTC).
Unit: loss = best held move's verdict minus held move's verdict (expected score); sum over a game's own turns; 0.01 = 7 Elo.
Baseline: today's rule replayed (soft from the game's real clock, stability, score drop, node share, hard abort at 3x).
All policies matched to the baseline's mean nodes per turn. Interval: bootstrap by game (one game per opening).
(a) hindsight per move, chosen on verdict A, valued on verdict B. (b) fitted expected gain of the next doubling against one price for all turns; cross-fitted by game.
BAR 1: (b) >= 5 Elo per game AND 95% interval above 0. Else closed.
Control: signals shuffled between turns must not beat a nodes-only rule. Planted: twice the nodes for today's rule must show about the known 76 Elo a doubling; a planted noisy copy of the true gain must be found.
Model fixed: boosted trees, default small size; hand rule <= 3 constants.

Second bar, fixed 29 Dec 00:45 UTC before any line of new.*.jsonl was read. BAR 1 as written was not met by the fitted stopping rule. Found after the fact on tr.*: the engine's schedule spends too much early.
Frozen rule: today's signals untouched, soft target x (60 + 1.6 n) percent, n = own turns since the start of play, at most 60; scaled by one constant fixed on tr.* to equal nodes.
Offline: on fresh games only, one clock a game: at least +5 Elo and 95% interval above 0. The reversed tilt must lose.
Then games at 10+0.1, same binary, option on against off. Replay cannot see changed futures, so games decide.
