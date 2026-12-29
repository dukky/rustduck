# Two ideas for better nets: tactical positions, ranking moves (29 December 2026)

Research branch, never merged. Fixed before any result.

## A. Tactical positions: ceiling
`src/aid.rs`. A node is *tactical* if the side to move is not in check and has a capture or promotion that does not lose material (SEE >= 0),
a wider set than "best move is a capture", so generous to the idea. In check the search never asks the net, so checks in the data cannot matter.
At negamax nodes with depth 1 to 5 the static value (after correction history and the hash bound) is replaced by the score of a separate search of
500 nodes with its own hash table (cleared each time), histories and evaluation cache; its nodes are not counted; answers are remembered by position within the game.
Changed: razoring, reverse futility, null move condition, improving, futility and late-move pruning by futility. Not changed: the raw value in the
hash table, correction history (it goes on learning the net's error), stand pat in quiescence.

Arms, 10,000 counted nodes a move, 1,000 games each against main, UHO openings:
- `a` tactical nodes; `b` as many quiet nodes chosen by a hash of the position; `c` tactical nodes get their own net value plus the correction
  (search minus net) of an unrelated tactical node, the same sizes as `a`. A stranger's value itself would lose trivially.
- `plant`: main with 15,000 nodes, which the match must see.
- **Bar: `a` >= +60, at least 30 above `b`, lower end above zero.**

**Why the bar alone is too kind, and the fairer ceiling.** A 500-node search looks deeper than the node it serves (depth 1 to 5), so `a` also buys free search,
which no net gives. The best nets known to us have about 30% less loss than ours at tactical positions (466 to 325, `learn-1228`), and 33% less at quiet ones.
Moving our value a fifth of the way to the search's removes 36% of the squared distance. So:
- `f` tactical nodes, value moved 20% of the way, also as stand pat in quiescence (a real net would be better there too); `g` the same at as many quiet nodes. 2,000 games each.
- `f` is about what the best net known would gain from tactical positions alone. **If `a` passes, the full attempt is proposed only if `f` is at least +15 with its lower end above zero.**
  If `f` cannot be run for its cost in quiescence, it is run on depth 1 to 5 only and said so.

**Changed after counting nodes and cost, before any game (09:50 UTC).** At 10,000 nodes about 3,600 nodes a move are tactical and 2,000 quiet. So `b` takes all quiet nodes and `a` all tactical ones: `a` has more nodes to
gain from, and if it is still not 30 above `b` the idea is closed; if it is, `a` is thinned to the number of quiet nodes and played again. A move costs 1 s on the Mac and 5 s on canada, a game a minute and five. So `a` and `b` are
played side by side in chunks on the same openings, up to 1,000 games each, with one look at 400 each: stop if the upper end of `a` is below +60, or the upper end of `a` minus `b` (by chunk) below +30, or if both parts of the bar are met
with the whole interval. `c` gets 200 games.

## B. Ranking moves
The 3,766 positions of `rule-search-1228` with a deep value for every legal move. Every net values each child by quiescence search (our own, same code in every build) at full window.
- **Ordering error** (the one candidate, fixed): over all pairs of moves of a position whose deep values differ, the cost (difference in expected score) of each pair that the net orders wrongly, divided by the sum over all pairs; mean over positions.
- Described only: loss of the move the net likes best; the same with a soft pair loss; quadratic error of the children's values.
- Nets: all of ours with a fixed-node match (100k) on OpenBench and a file on its site, joined through common opponents; Elo by weighted least squares over the matches.
- Loss for comparison: val-g19 sample, each net at its best scale, and the figures recorded in the documents where they exist.
- **Bar: scatter (standard deviation of the residuals around the line, game noise removed) at most 3.6 Elo, and smaller than the loss's on the same nets.** Also shown without the nets with
  relation inputs, whose gain of 70 Elo would make almost any measure look good. Control: deep values shuffled among the moves of a position must predict nothing.
- Judge: 500 positions valued again by Stockfish (benchmark use); the ordering error against its values must rank the nets the same way.
