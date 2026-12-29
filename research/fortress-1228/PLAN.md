# Fixed 28 Dec 2026, before any result was seen
Data: ladder games of 24-26 Dec (120+1 normalised, 5-piece tables, draw adjudication: both sides within 0.10 for 8 moves from move 40; resign 6.00 x3).
Phantom game (strong side): Rustduck's score >= T (1.0/1.5/2.0) on 20 or more consecutive own moves with more than 5 pieces, and the game is not won.
Phantom game (weak side, seen by opponent): same with the opponent's score against us.
Conversion: at an even match 1 Elo = 0.00144 points a game.
Loosest bound: every phantom game is turned into a win: 0.5 points each (1.0 if lost).
Ceiling: at each of our decisions before the first dead position, value of best alternative by playouts of main against itself, minus value of the game move. Alternatives chosen with one set of playouts, valued with a fresh one.
Dead: all playouts from the position drawn (fresh set).
BAR: upper end of the 95% interval (bootstrap by game) of the ceiling >= 2 Elo against opponents within 100 Elo of us; else closed.
Controls: (a) won games with the same score run must not be called dead / show no gain; (b) known fortresses must be called dead; (c) planted: the move into a known fortress with a winning alternative must show the gain.
Flat score: logistic forecast of draw from score alone, against score + change over the last 10 own moves + clock; folds by game. Useful if held-out log loss at score >= 1.0 falls by 2% or more over score + clock (clock is already in the engine).
## Stage details, fixed after the counts (209 draws at >= 1.0; 390 losses) and before any playout
Strong side, all 209: A) after our 10th move of the run, 8 playouts at ~10k nodes a move; dead = at least 7 drawn. B) dead games only: 6 decisions spread from 10 own moves before the run to its 10th move, the 2 best moves other than the game move (300k nodes each, score > 0), 4 playouts each to choose the best; it is valued with 16 fresh playouts. Gain = value - 0.5, never below 0 per choice (the engine may keep its move).
Weak side, random losses: the same 6 decisions over the span where our score lies between -0.5 and -3.0, 2 alternatives, 4 playouts; chosen by drawn AND the opponent showing >= 1.0 for 20 own moves of the playout; 16 fresh for the choice and 16 for the game move. Gain = 0.5 x (fortress draws of the choice - fortress draws of the game move).
Playout ends: table result at <= 5 pieces, game rules, both within 0.10 for 16 plies after ply 40, or |score| >= 6 for 6 plies.
## Correction, 22:30 UTC, after 5 strong-side games: the stage B baseline was missing
Value - 0.5 credits the oracle for replaying a position that was not yet dead. Pass 2, dead games only: at each of the 6 decisions, 8 playouts after the game move; the oracle may object only where at least 7 are drawn; among those decisions the alternative with the best choosing score is valued with 16 fresh playouts, and the game move there with 16 more. This is the main number; value - 0.5 is kept as a looser upper bound.
## 22:55 UTC, new timetable (answer by 00:00); fixed after seeing 161 of 209 strong games (0.41 [0.27, 0.55] Elo, dead-at-move-10 games only), before any losses
Games not yet dead at the run's 10th move were given 0, but they can die later. Pass 3 replaces pass 2, random order over all measured strong games: bisect our own moves (8 playouts, dead = 7 drawn) between 10 moves before the run (or its 10th move, if that is alive) and the last move, or the 10th move if that is dead, to find the move that killed the game; there the 3 best other moves (score > 0), 4 playouts each to choose, 16 fresh for the choice and 16 for the game move. Gain = difference. Weak side as planned, in random order. Both stop at 23:45; the sample reached counts.
