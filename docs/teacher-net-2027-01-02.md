# A teacher net that never plays (2 January 2027)

Owner's question: a net may be slow if it only scores our training positions. Which net would that be, and would the fast net learn more from its scores than from today's labels?

## 1. The free test of the ceiling. Rules, written 11:03 UTC, before any new number

**Positions.** The 11,904 of `rescore-net-1226` with a search of one million nodes by release 1.0 (judge B): 7,936 of our own games (pool8, November seeds, D20xx, held-out val-g19), 3,968 of Lc0 (2024 and the held-out March). One a game.
**Second judge, S:** Stockfish 19, 250,000 nodes, on the same positions. Third witness: the results of the games, on all 83,000 positions of that study, where a candidate has been computed there.
Other engines measure here; nothing of ours is trained on their output.

**Candidates,** each alone and blended with the stored score (weight and both scales fitted on one half, read on the other, 95% intervals):

- net alone: main's, `h1024bl`, the 1/10-scale nets with pawn pairs (`pairs-s2`), with file facts (`pf-s2`), with king zone, mobility and loose pieces (`pieces-s2`), **with all pairs of men (`ap32h-s2`, +12.8)**; main's with `ap32h-s2` averaged; all of them averaged;
- searches of 300, 1,000 and 5,000 nodes with main's net and with `ap32h-s2`;
- **the yardstick: Stockfish 19's static value**, a net about 100 Elo better than ours at equal nodes in our own search. It stands for a teacher better than any we could train. Read with judge B only (judge S shares its net).

**What counts** is not how close a teacher is, but how much closer the *blended label* gets than the blend with main's own net. That one has been tried: `h1024bl`, a full-size net on such labels, -2 [-6, +2] on the clock.

- **A teacher is worth a card** only if its blended label has at least 5 points less squared error (in percent of today's label's) than the blend with main's net, on our own positions, with both judges, intervals clear of 0.
- **If the yardstick itself does not reach 5 points, a net alone is closed as a teacher** for this blend, whatever its design: even a net 100 Elo better would hardly change the labels.
- Anything between: said as such.

**A second reading, no bar.** A student learns only what is systematic in its labels; noise averages out. So: which part of (truth - label) and of (teacher - label) can be foretold from simple facts of the position (material, phase, pawns, kings, main's value), fitted on one half of the positions and read on the other?

**Added 11:45 UTC, after the first numbers for judge B on the list above, before any number of this part. One look, all moves, or a small search?** (The owner's question: does a teacher reopen the net that reasons over moves and replies?) Same positions, same way of reading, main's net everywhere:

- (a) the net once; (b1) over all legal moves, best of them (about 30 evaluations), plain and with quiescence; (b2) over all moves and replies, minimax (about 1,000), plain and with quiescence; alpha-beta of 50, 200, 1,000 (and 300, 5,000) nodes;
- (c) a fitted formula on what (b2) knows (best, second and third move, soft minima over moves, number of good moves) beside (a): the bound for a layer that looks at replies inside the net.
- **No such layer is needed in a teacher if** 30 to 200 evaluations already bring at least two thirds of what 5,000 nodes bring over (a), blended with the label. **It has a reason again if** that takes thousands **and** (c) brings at least two thirds of it from two plies. If it takes thousands and (c) falls short, two plies are not enough for a layer either.
