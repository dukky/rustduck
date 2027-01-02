# Do two evaluators that disagree point at wrong prunes? (2 January 2027)

## Verdict: do not go on to step 2

The second net knows something, but little, and the disagreement itself adds nothing to the plain mean of the two nets.
By the letter of the bars the whole signal lands **between** (not worth step 2, not proven empty); a full second net is ruled out by price.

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

## Notes made after a trial of the tools on 20 games, before the full data
- Rules unchanged. The trial's ranges were 3 to 4 times too wide for the bar, so near beta more nodes are recorded (1 in 50 instead of 1 in 200 at depth 1, and so on), far over beta fewer.
- **Control 2 is empty by construction**: both nets give the mirrored position the identical value (3,000 of 3,000). In its place, as an extra and not as a null control: the same net with the other side to move.
  That is a second opinion too, without a second net.
- A second set at 250,000 nodes a move checks whether the answer depends on the budget.

# Results

200 games at 25,000 nodes a move (647 million nodes, 5.4 million futility decisions with 187,111 costly, 18,235 of them where today's rule cuts; 612,000 nodes with dropped quiets, 61,414 costly) and
40 games at 250,000. Tables: `research/disagreement-0102/results/`. The 20 trial games are not in them.

**Recorder off and on, the search is main's**: bench 134095, and 200 positions at 25,000 to 200,000 nodes give the same 2,582 lines of search output (depths, scores, node counts, lines).

How often today's prunes are costly, 25,000 nodes: reverse futility 1.66% at depth 1, 1.34% at depth 2, 0.21% at depth 3, under 0.1% above. Nodes that dropped quiets: 16% at depth 1, 12% at 2, 9% at 3.

## Nodes saved at today's number of costly errors, percent of all nodes, less the baseline (25,000 nodes)
| added to what the node knows | reverse futility | late quiets (undoing the prune until half the errors are gone) |
|---|---|---|
| **difference of the two nets** | **+1.28 [-0.19, +2.46]** | +0.03 [-0.03, +0.11] |
| control: difference shuffled | +0.22 [-0.77, +0.49] | -0.03 [-0.05, +0.01] |
| margins of the mean, no difference | +1.39 [-0.34, +2.49] | -0.02 [-0.09, +0.05] |
| margins of the mean and the difference | +0.61 [-0.66, +1.58] | +0.02 [-0.04, +0.09] |
| absolute difference only | +0.19 [-1.33, +0.88] | -0.04 [-0.08, +0.00] |
| planted answer, d' 0.3 | +1.67 [+0.24, +2.55] | +0.23 [+0.18, +0.29] |
| extra: same net, other side to move | +2.96 [+1.40, +3.88] | +0.05 [-0.01, +0.10] |

- Difference less shuffled: +1.06 [+0.16, +2.43]. So there is a signal.
- **Difference on top of the mean: -0.79 [-1.73, +0.89].** What the second net brings is a slightly better margin, not a warning.
- Where today's rule cuts, the difference is worth d' 0.42 over the baseline, the mean alone 0.36, both together 0.42. The excluded-value study needed 0.9 to break even at equal nodes, on another decision.
- 250,000 nodes: +1.30 [-3.02, +5.86], on top of the mean +0.07 [-4.36, +2.46]. Same picture, too wide to decide anything.

## Elo and price
| | Elo |
|---|---|
| both prunes, long-game scale (0.85 for 1%) | +1.1 [-0.2, +2.2] |
| both prunes, generous scale (1.44 for 1%) | +1.9 [-0.3, +3.7] |
| the difference beyond the mean, generous scale | upper end about +1.4 |
| price with a shared first layer (2% of time, a guess, width lost not counted) | 1.7 |
| price of the full second net: 333,000 against 867,000 nodes a second, 2.6 times the time | about 80 |

(Ranges of the two prunes are added end to end, a little too wide.)

- Full second net: closed, by a factor of 20.
- Shared first layer: the estimate (+1.1) is under the price, its lower end is under 0 and it does not beat the mean-only arm. All three conditions for step 2 fail. The rule for "closed" (generous upper end under 1.7) is not met for the whole
  signal; it is met for disagreement proper, the idea's own claim.

## Doubts
- Nested savings are counted more than once (today's rule "saves" 105% of all nodes), so the true figures are smaller. That favours the idea.
- Counting wrong prunes has misled here before: halved margins at depth 3 to 7 looked right in such counts and lost 13 Elo in games.
- The judge is our own search 2 plies deeper with today's net. It may share the first net's mistakes, which hides some of what a second net could see.
- The second net is a 1/10-scale net. A second one as strong as the first would disagree less and with more reason.
- Control 2, as planned, could not say anything (identical values by construction).

## What would reopen it
- A second opinion that costs almost nothing, with at least 2% of nodes at equal errors **on top of the mean**, lower end over 0.
- Or a two-view net built for another reason, which would make the difference free: then even +1 Elo is worth a game test.

## Found on the way
The **same net asked with the other side to move** (what the opponent would threaten) says more than the second net: +2.96 [+1.40, +3.88] at 25,000 nodes, d' 0.71. It needs no second net and no new accumulators, only another pass of the head.
At 250,000 nodes +2.18 [-1.85, +7.34], unproven. On the long-game scale 2.5 Elo [1.2, 3.3] before its cost, which is not measured, and with the same overcount. It was an extra arm, so it has to be repeated on fresh games, and an earlier
study asked for 8% at equal errors before it built such a rule. Not proposed as a leap; at best a small patch.

## To repeat
`play.py` (games), `rows.py`, `nets.py` (the engine of `net-mean-1231`, with `given` in `print_opinion` set to 0 for speed), `fit.py`; `same.py` compares trees with main's.
