# Training the net at the thresholds the search faced, 1 January 2027

Work in progress. Section 1 was written and committed before the related branches (value-ceiling-1230, net-gain-1229, self-taught-net-1229, bet-clusters-1231) were read.

## 1. First design, written blind

**What the proposal is, in one line of algebra.** Let f be the net's value, t the threshold carried back to the net's scale (after clock fading, correction history and the margin), y the value of a deeper search. A wrong decision costs about |y - t|. Smooth the decision over the spread s of the offsets
(the same position meets different corrections): the expected regret is |y - t| * P(wrong side), and its gradient in f is **bell((f - t)/s) * (y - t)**. The ordinary squared loss has the gradient y - f. Where the bell is not small, f is close to t, so the two gradients are the same but for the weight:
**training on thresholds is, to first order, ordinary value training with each position weighted by how close its value lay to a real threshold.** So:

- It brings no new information about the position. With unlimited capacity and data both losses have the same answer (the mean, or the median if errors are lopsided), and the gain is nil.
- A gain needs (a) a net too small for its task, so that accuracy can be moved from positions whose decision is clear to those on the edge; and (b) edge positions that can be told from the others by their features. With (a) alone the shuffled control gains as much, as it keeps the spread of f - t.
- Real against shuffled is therefore a test of (b) only: do positions near a threshold look different, beyond score and phase? Against value training it tests (a) and (b) together.
- Second-order parts that weighting does not have: the middle value instead of the mean where errors are lopsided, and a cost that need not be the same for the two mistakes (a false cut loses the value, a missed cut only nodes).

**Arms.** All start from one net, same positions, labels, order, steps. V: value loss. T: value loss + threshold term with the real t. S: the same with t swapped among positions of like static score, phase, kind of node and distance |f - t| kept by swapping the distance, not the raw number. W: value loss with the bell as weight
(tells whether the "decision" part matters beyond the weights). The shipped net is a fourth player: whatever V gains over it belongs to the labels.

**Labels.** One full-window own search of n nodes per position, standing pat and reverse futility switched off at the root only, hash cleared. The value y serves all arms, so V has exactly the same information. An inequality counts only if |y - t| exceeds a noise band measured by repeating a sample with 8 times the nodes.

**Sampling.** Log every n-th stand-pat and reverse-futility test of ordinary searches from fresh own games (kind, depth, t on the net's scale, f), cuts and continuations alike, before any outcome is known. Split by game.

**First kill, offline but about possibility only:** a specialist trained on the threshold term alone, with no duty to stay a good value. If even it cannot make clearly fewer costly errors than V on held-out games, nothing is there to trade. Prediction before reading anything else: V beats shipped a little on
these labels; T beats V by a few percent of the regret; T equals S within noise.
