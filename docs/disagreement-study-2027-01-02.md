# Do two evaluators that disagree point at wrong prunes? (2 January 2027)

Research branch `disagreement-0102`, step 1 of [the idea](bounded-audit-and-disagreement-2027-01-01.md), never merged. Recorder in
`src/dis.rs` (`DisMode`, off by default), tools in `research/disagreement-0102/`. No rule in the engine, no games against another version.

# Rules, written before any data

## What is recorded
Fresh self-play from UHO openings, 25,000 nodes a move, one thread, both sides recorded. Nets: the two of `net-mean-1231`, today's embedded net and the
1/10-scale `rel512c` (other width, other data, other training: more unlike than two seeds). The recorder writes each position; the
second net and the controls are evaluated afterwards from the position, so the search is main's.

**Reverse futility.** Null-window nodes outside check, depth 1 to 7, static value at least beta - 50, cut or not (a sample, weighted back).
A second engine with its own tables searches the node *without that cut at this node*, at its own depth and 2 plies deeper.
- **Costly**: the value 2 plies deeper is under beta AND no other move of the parent beats the parent's alpha (excluded search at the parent's own depth).
  Then a cut here makes the parent fail low when it should not: its decision changes. Under beta alone is "wrong", reported beside it.
- **What a cut saves**: the nodes of the search without the cut at the node's own depth. Nested decisions are added up as if
  independent, which overstates savings, in favour of the idea.
- Children of the null move, of ProbCut and of a singular verification, and children of the root, are left out.

**Late quiets** (cheap with the same code): null-window nodes of depth 1 to 8 that failed low after the move-count or the futility rule dropped quiets.
Costly: the search without these two rules at this node beats alpha at the node's depth and also 2 plies deeper.

## Comparison
Boosted trees on everything the node knows: depth, margin (raw, corrected, refined), beta, improving and by how much, expected kind, PV flag, hash bound, depth, score and move,
history of the move that led here, its place and stage, piece count, pieces under attack, best capture, 50-move clock, ply. Fitted and read by game, 5 folds, intervals by bootstrap over games.
- **Signal**: the same plus the difference of the two nets, signed and absolute.
- **Mean only**: the same plus the margin of the mean of both nets. What the signal adds to this is disagreement proper; the mean itself already has its answer (+14.9 [6.0, 23.9] when free).
- **Control 1**: the difference shuffled among positions of the same depth, margin band, kind and piece count. **Control 2**: the same net on an equal position (mirrored left to right, castling rights dropped; if the
  net gives the identical value by construction, that is reported and the control says nothing).
- **Planted control**: a blurred copy of the true answer with d' 0.3. If the method cannot see it, a "no" is worth nothing.

**G** = nodes saved as a share of all nodes, signal minus baseline, each cutting where its forecast of a costly error per node saved is lowest, until both make as many costly errors at each depth as today's rule does.

## Elo and price
Scale of `excluded-value-0101`: a doubling is worth about 100 Elo at 25,000 nodes and 55 to 65 in long games, 10% of time 8.5 Elo. So 1% of nodes is 1.4 Elo (generous) or 0.85 (long games).
- **Price, shared first layer**: at least a second small head, 2% of time (a guess taken from the bounded-net study, on the low side; the width lost by sharing comes on top): **1.7 Elo**.
- **Price, a full second net**: measured on this machine as the loss of speed with `net-mean-1231`'s engine.

## Verdict
- **Closed** if the upper 95% end of G on the generous scale, both prunes added, is under 1.7 Elo; also closed if the signal does not beat both controls.
- **Worth step 2** only if G's estimate on the long-game scale is at least 1.7 Elo, its lower end is over 0 and it beats the mean-only arm.
- Between: not proven, said as such, with what would settle it.
