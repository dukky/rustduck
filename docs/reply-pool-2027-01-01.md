# Learn which moves survive a reply

Research proposal, 1 January. Keep dynamic layers and the tree of tables in their current order. Try this as the next independent architecture study. No training, games or compute allocation here.

## What the last trials suggest

* [Cheap facts](https://github.com/dukky/rustduck/blob/43f0e007/docs/cheap-inputs-2027-01-01.md) retained 2.09/2.25% relative loss gain at 512 columns. Mobility and safe checks already ask about possibilities.
* [Factored pairs at 100M](https://github.com/dukky/rustduck/blob/55ffada3/docs/factored-pairs-2027-01-01.md) add only 0.24 percentage points on H for rank two over a second linear path. The full pair table is strongest in sparse endings. Keep the linear and range controls. Cheap facts and dense pairs measure different comparisons.
* [Destination masks](https://github.com/dukky/rustduck/blob/8b4eb0c9/docs/bet-destinations-2026-12-31.md) looked excellent at 128 columns and added essentially nothing to a frozen full net. The quiet rescue won at fixed nodes and lost on the clock. Neither result makes another collection of counts or an expensive search at every leaf attractive.

A missing distinction is whether **the same move** achieves a goal and removes every relevant reply. Consider two positions with two candidate moves each. Only move A creates a useful threat. In one position the dangerous countercheck is available only after B. In the other it is available only after A. The totals of threats, checks and replies can agree. The answer differs. This is a hypothesis about what is economical to learn, not a claim that NNUE cannot represent it.

## A layer of 64 small minimax problems

Give each move a learned vector of offers, and each opposing reply a learned vector of vetoes. Start with shared embeddings indexed by moving piece, origin, destination, promotion and victim, canonicalized from the root player's perspective. A reply token must mean the same thing wherever reused within a position. Context from the root may condition both tables. Keep terminal outcomes explicit. For each channel compute

    survives[j] = max over moves m of min(offer[m,j], 1 - max over replies r after m of veto[r,j])

With binary values, a single machine word carries 64 channels. The expression becomes

    result = OR over m of (offer[m] AND NOT (OR over replies after m of veto[r]))

Each channel can have a different witness move. Feed the vector to the net before the pairwise activation and compare with a direct head input. The final scalar still comes from the evaluator. Never infer a legal cutoff or a single winning move from these bits. A goal can combine unrelated vetoes. Cheap independent tags also cannot express an arbitrary relationship between a move and a reply. Measure that limitation with an expensive pair-conditioned arm.

Train from ordinary position targets. Begin with real values in [0,1], smooth extrema normalized for set size, then hard extrema, then sparse binary tags with a straight-through gradient. Monitor per-channel prevalence and how many distinct moves receive gradients. At 30 replies, independent 50% veto bits leave a move alive about once per billion. Start near 1/30 per veto, about 36% survival before the offer filter. Tune offer sparsity too. Correlated replies make empirical occupancy decisive.

Related work motivates the operators. [Neural Logic Machines](https://arxiv.org/abs/1904.11694) learn quantified relations, [TreeQN](https://arxiv.org/abs/1710.11417) trains a tree backup inside a value model, and [convolutional logic gates](https://arxiv.org/abs/2411.04732) demonstrate learned Boolean inference. None establishes chess strength or CPU viability for this design.

## What can be shared

If several moves permit exactly the same replies, OR their offers first. If a veto applies to every move in a group, apply it once to the group's combined result. Recursively split on a reply present in about half the remaining sets. This identity also holds for hard real min and max by distributivity. It need not hold during smoothing.

[The checker](../scripts/diag/reply_pool.py) uses the repository board reader and seeded random tags. Run the commands in its header. Exact means agreement with direct pooling on the same generated move lists. The test cannot establish legal move generation independently.

| Source | Boards | First moves | Move–reply pairs | Distinct reply sets summed by board | Veto terms after factoring |
|---|---:|---:|---:|---:|---:|
| Opening suite | 24 | 774 | 23,015 | 297 | 2,112 |
| Selected Clover misses | 31 | 1,006 | 39,054 | 598 | 5,439 |

That is 8.22 times fewer veto terms overall. The selected boards compress less. Both sets are diagnostics only. This excludes generating the legal moves, building the sets, splitting, reading offers and feeding the evaluator. **No speedup or chess gain has been measured.** Keep this Python algorithm as a reference only.

## How to decide cheaply

1. **Test the binding itself.** Plant the A/B example in synthetic graphs with fixed row and column counts, swapping edges so the answer flips. Include a second plant requiring a specific move–reply interaction. The shared model should solve the first. Only the joint model need solve the second.
2. **Measure the ceiling on chess.** Cache legal two-ply graphs offline for a bounded sample from permitted training games. First compare the strong baseline including cheap facts, extra ordinary lanes, offers alone, independent pools of both sides, matched random edge swaps preserving both degrees, the intact layer and a pair-conditioned version. Give the baseline access to the same check and terminal flags. Split by game before fitting, match training order, and report quiet search leaves separately. Calibrate on a separate split. Use fresh held-out data, never train on validation. If a frozen probe cannot recover a known positive cheap input, its negative verdict is inconclusive.
3. **Proposed decision rule.** Advance to a full screen if intact beats the strongest ordinary control by at least 1% relative loss on both clean sets at 512 columns, beats the rewired control with a game-block 95% interval above zero, and repeats across seeds. Check whether the extra gain survives quiescence in paired move choices. If rewiring retains the gain, try the cheaper independent pools. If only joint conditioning wins, the shared implementation has failed. A 1% pass justifies investigation. It does not establish a leap.
4. **Test cost before a large run.** In parallel with the small screen, price a restricted graph using only captures onto the moved piece as replies. Intersect candidate destinations with existing opponent attacks. Correct sliders uncovered by vacating the origin and explicitly measure pinned pieces, checks, king moves and special moves against the reference. For a broader graph, represent the first moves as bit indices and construct each threat's surviving subset by removing captures of its source, interpositions and escapes of its target, then adding newly opened threats. Treat this as approximate until verified. Never run a legal two-ply generator per production leaf. Compare restricted and full outputs and loss. Charge all construction, including refreshes, on search traces.
5. **Require a path to scale.** Compare 16, 64 and 256 channels and a second round where replies have answers of their own. If the second round adds nothing, this may be a useful feature. If gains grow with depth and survive compression, that is the reason to fund a new evaluator family. At 76 Elo per doubling, 5%, 10% and 25% extra time cost roughly 5, 10 and 24 Elo. Require fixed-node and equal-clock games through the normal gates.
