# The picker, frozen before any game of the killing test

A position (side to move not in check) is **picked** if its forecast is at or above the threshold. The forecast is the expected
damage left after quiescence, in hundredths of a point, fitted by least squares on 15,613 judged places (`step0.py`). It reads
only the board and the present net's own raw value of it: no search, no limit, no use, no history, no older net.

**Read from the board**
- A knight, bishop, rook or queen *hangs* if an enemy piece attacks it and either nothing defends it, or the cheapest attacker is worth less than it (1, 3, 3, 5, 9; king 99).
- `h1`, `h2`: number of hanging pieces of the opponent, of the side to move. `b1`, `b2`: worth of the largest of each (0 if none).
- `p`: pinned pieces and pawns of both sides (pinned to their king). `m`: worth of all knights, bishops, rooks and queens.
- `v = 1 / (1 + exp(-raw / 173))`: the net's value as expected score; `u = v (1 - v)`: how open the game is. `[x]` is 1 if true, else 0.

**Forecast** =
1.26636 − 0.0761428 h1 + 0.1288 h2 + 0.096535 b1 + 0.10897 b2 + 0.203851 p − 0.00597193 m
+ 0.734845 [h1>0] − 0.18304 [h2>0] − 0.339919 [h1>0 and h2>0] − 1.72299 v + 1.38825 u + 0.0576879 u m − 6.07993 u [h1>0]

**In words:** the side to move stands worse by the net's view, and there is something to win: an enemy piece hangs (most of all when the net calls the game decided), there are pins, or many pieces are on the board.

**Difference from the plan:** the plan's forecast also used how far the old net and the new one disagree. Without it the picked fifth holds 44% of the damage left instead of 48%; with it every test and every use needs a second net.

**Threshold and counts:** THRESHOLDTEXT
