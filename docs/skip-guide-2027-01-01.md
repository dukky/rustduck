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
