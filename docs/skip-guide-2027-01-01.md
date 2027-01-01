# A guide for which moves to skip (1 January 2027)

Branch `skip-guide-0101`, tools in `research/skip-guide-0101/`. Follows docs/limit-test-2027-01-01.md (branch `limit-test-0101`): what accuracy is there for what price, and does it win games?

## Designs, written before reading the related branches (1 January, 14:20 UTC)
Price: node-times for each node with a move loop, all moves together (limit test: 1.4 keeps half the prize, 3 eats it).

1. **Formula.** Log odds that a move matters = table (depth, move number, kind of move) + curves of the static value against alpha, each history table, SEE, improving, hash entry. Integers, one sum a move. Price about 0.05.
2. **Board facts from the maps we hold**: leaves an attacked square, enters one, attacks a greater piece, gives check, near the king, passed pawn. Added to 1.
3. **Refutation of the moves already searched here**: the reply that beat the last one lies in the hash table, still warm. Does this move answer it (moves the piece that it takes, guards or blocks its square, takes the piece that replied)? And how far below alpha did the moves so far fall?
4. **What is remembered of the child**: hash entry or cached net value of the position after the move, where there is one. Free accuracy of the dear kind ("net after the move") for part of the moves; one memory load each.
5. **Head on the net**: the net's activations at the node (ready) give 8 or 16 numbers, each piece kind and square a vector; the product is the move's mark. Trained on the yes/no, and as a second form on the net's value after the move minus the value before (a dense, noise-free teacher), which then enters 1.
6. 5 with 2 as further inputs.
7. **Speaks only where it counts**: 1 settles the clear cases; 5 is run only at nodes that hold moves within a band round the threshold.
8. **Bound of what one can know**: boosted trees over everything in 1 to 4, to see what the cheap forms leave on the table.

Use: one threshold in log odds that may move with depth replaces move count, futility and the two SEE prunes: a move under it is skipped, any other searched.

## Bars, written 14:37 UTC, before the first game
Form in play: a sum of 22 small tables (4,668 numbers, full guide) or 10 (plain formula: only what main's rules read today), fitted on 5,000 searches of our own games at 25,000 nodes; the mark adds the log of what an error costs at that depth over what the move costs. One threshold (`GuideSkip`) with a slope by depth (`GuideSlope`) replaces move count, futility and both SEE prunes up to depth 8.
- **Threshold**: chosen at 10,000 nodes a move on one set of openings (seed 11), at most eight settings, 600 games each. The chosen one is then judged on others.
- **Free, 25,000 nodes, 4,000 games against main**: PASS = lower end above 0 and at least +15; CLOSED = upper end under +10; else marginal. The shuffled guide must lose at least 100; the full guide must beat the plain formula (lower end above 0 in the difference), else the new facts carry nothing.
- **Cost paid**: speed work first, then the same with nodes scaled by the measured time a node; worth going on if the free gain minus 60 Elo a doubling of the slowdown is above +5.
- **100,000 nodes** (4,000 games): at least half of the gain at 25,000. Then the clock.
- **Instrument**: with the guide off the bench is main's 134095; the marks of the engine equal those of the fit in all of 41,078 logged decisions.

## Offline: accuracy against price (held-out games, 25,000-node searches, null window, not in check, all but first and hash moves)
"Right above wrong": share of pairs ranked rightly. "Harm": nodes that lose their last good move, each weighted by the mean size of its subtree, at the same nodes as main's rules (main = 1). "Nodes": cost of the moves searched at main's harm. The label: does the move, unreduced and 2 plies deeper than the engine, beat alpha?

| form | right above wrong | harm | nodes | price |
|---|---|---|---|---|
| main's rules (move count, futility, SEE) | - | 1 | 1 | 1 |
| plain formula: what main's rules read, 10 tables | 91.1% | 0.86 | 0.95 | time a node x1.05 |
| **full: + attack facts of the move, 21 tables** | 92.3 to 92.5% | 0.72 | 0.90 | x1.11 (x1.24 before the speed work) |
| the same + answers to the last refutation | 92.4% | 0.74 | 0.90 | one hash probe a move: dropped, no gain |
| more pair and triple tables (3 sets tried) | 92.3% | 0.72 to 0.74 | 0.90 to 0.92 | no gain |
| boosted trees on the same facts (bound) | 93.4% | 0.60 | 0.85 | not measured |
| full + head on the net's activations, 16 or 64 wide, taught the change of value | 92.6% | 0.73 to 0.74 | 0.90 to 0.91 | one more layer |
| full + head taught the yes/no directly | 92.0% | 0.83 | 0.95 | |
| full + the net's true value after the move | 94.3% | 0.44 | 0.78 | a net call a move |
| + quiescence after the move (5,000-node logs, trees) | 96.4% | 0.17 | 0.58 | too dear |

- **Head: parked.** At today's price it would need about 90% of the change of value, and it reaches 40%. It comes back if it gets cheaper or is trained together with the net. It explains 40% of the change of value on held-out games. With the true change blurred on purpose, 60% explained would give harm 0.60, 75%: 0.59, 90%: 0.49, all: 0.44 (tables alone 0.72). So it pays only when it is nearly the net itself.
- **What carries it** (trees, leaving one group out; all facts 0.60): without the attack facts 0.70, without SEE 0.65, without the last refutation 0.62.
- **Labels hold up**: the fit from 25,000-node searches, read on labels 4 plies deeper: 91.9% (harm 0.70); on 100,000-node searches 89.7% (0.90), and 4 plies deeper there 90.1% (1.6, only 26 games: no more than noise). At depth 3 and up harm is under main's on every set.
- **Correction to the limit study**: it read the net's value after the move against alpha uncorrected. With the node's own correction (history, hash) carried over it ranks much better: among quiets dropped by move count at depth 2 to 3, 84.5% of pairs instead of 68.9%.
- **Rescue** (same quiets, 1.45% matter, 5,000-node logs): when a quarter of the good ones are found the full guide is right 14%, plain formula 6%, static value 4%, history 1.7%.

Where the guide speaks: of all good quiets that it keeps, 1.5% lie at nodes where the futility value is more than 25 under alpha, and those nodes hold 40% of the quiets. There today's rules stay (`GuideBand`).

## Threshold table (10,000 nodes a move, server london, against the same binary with the guide off)
| setting | build | games | Elo, 95% by pair |
|---|---|---|---|
| full, GuideSkip 180, slope 0 | g2 (66bd9a54) | 600 | +14.5 [-4, +33] |
| plain formula, 180, 0 | g2 | 600 | -25.5 [-44, -8] |
| full, 130, slope 30 | g2 | 136 in two runs, stopped | about -15, too few |

+14.5 is the first setting tried and the only full one that ran to its end, not the best of several. 180 was set beforehand: it is where the guide spends main's nodes offline (-177).

## Changes after the review (15:10 UTC)
1. A checking move is never skipped (`GuideChecks` 0). Before, mates took 12 to 18 times the nodes.
2. Singular verification keeps today's rules (`GuideVerify` 0): the fit never saw such nodes.
3. The shuffled control deals marks only among moves of the same depth, kind and place in the list.
4. The cost table is now made from training games only. It moves the offline figures by less than 0.002 in pairs ranked and 0.01 in harm.
5. Speed: tables written out as code, nothing looked up twice, SEE left out between two squares they do not attack, the refutation dropped, the band above.
