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

## Bars, written 14:45 UTC, before the first game
Form in play: a sum of 22 small tables (4,668 numbers, full guide) or 10 (plain formula: only what main's rules read today), fitted on 5,000 searches of our own games at 25,000 nodes; the mark adds the log of what an error costs at that depth over what the move costs. One threshold (`GuideSkip`) with a slope by depth (`GuideSlope`) replaces move count, futility and both SEE prunes up to depth 8.
- **Threshold**: chosen at 10,000 nodes a move on one set of openings (seed 11), at most eight settings, 600 games each. The chosen one is then judged on others.
- **Free, 25,000 nodes, 4,000 games against main**: PASS = lower end above 0 and at least +15; CLOSED = upper end under +10; else marginal. The shuffled guide must lose at least 100; the full guide must beat the plain formula (lower end above 0 in the difference), else the new facts carry nothing.
- **Cost paid**: speed work first, then the same with nodes scaled by the measured time a node; worth going on if the free gain minus 60 Elo a doubling of the slowdown is above +5.
- **100,000 nodes** (4,000 games): at least half of the gain at 25,000. Then the clock.
- **Instrument**: with the guide off the bench is main's 134095; the marks of the engine equal those of the fit in all of 41,078 logged decisions.
