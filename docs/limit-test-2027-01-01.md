# Limit test: how much smaller could our search tree be? (1 January 2027)

Research branch `limit-test-0101`, never merged. Hooks in `src/limit.rs` (cargo feature `limit`; without it the engine is main, bench 134095), tools in `research/limit-test-0101/`.

# Rules, written before any result (1 January, before the first run on the server)

## The oracle
A second engine, with its own hash table and histories, answers questions of the searching engine. Its nodes are never counted. It says only yes or no:
- **move**: searched without reduction, and `LtDeep` = 2 plies deeper than the engine would, does this move beat alpha? (also measured with 0 plies: pure saving, no deeper knowledge)
- **node**: does this null-window node fail high, searched 2 plies deeper? Where it does not, all its moves count as "does not matter".
- **singular**: the verification search's own answer. **Captures in quiescence**: does quiescence after the capture beat alpha?

Blurred: the yes or no becomes a noisy signal of strength d' (log evidence = d' times a normal variable with mean +-d'/2), fixed for each position and move, so that asking again does not average the noise away. d' 1 alone ranks a right move above a wrong one 76% of the time, 2: 92%, 3: 98%. It is added to
what the engine knows already (a table of log odds by depth, move number, kind of move, history, static value against alpha, node type, fitted from logs of the plain engine). d' 0 must play like the plain engine.

What the engine does with the evidence, by kind (each can be switched alone): **order** (all moves sorted by rank and evidence), **reductions** (0.5 ply per nat, at most 3 more; fewer for good evidence), **pruning** (skip when the log odds fall under -4, up to depth 8; rescue pruned moves with odds over 1:2), **null move and ProbCut** tried only where the node
is likely to fail high, **singular** questions answered free, **captures in quiescence** sorted and skipped, **re-searches** after a false alarm dropped, **root** order and reductions.

- **(a) hindsight**, for reference: everything, exact, any depth, first moves reduced too.
- **(b) exact oracle in today's rule forms**: all kinds but the root (there the oracle all but names the move to play), exact.
- **(c) blurred**: the same at d' 0, 0.5, 1, 1.5, 2, 3. The strength of use (mild: 0.25 ply, 2 plies, -6; middle as above; strong: 1 ply, 4 plies, -3) is chosen for each d' by 300 games on one set of openings; the final figure comes from other openings.

**What accuracy is plausible** is measured, not guessed: from logged decisions of the plain engine, split by game, the loss of a fitted model is turned into the d' with the same loss. "Instant" = everything known at the node and the net's value after the move. "Small search" = also a 100-node search after the move, which no instant
predictor is likely to beat. **Plausible = the middle of the two.** A second family replaces the blurred truth by those real signals, whose mistakes lie where real mistakes lie.

## Quality
Games at equal counted nodes, 5,000 a move, UHO openings in pairs, against the plain engine in the same binary. The scale: the plain engine with 1.4, 2, 2.8, 4 and 8 times the nodes against itself at 5,000. An arm is worth the multiple of nodes that gives the same Elo. At least 1,000 games an arm for the main ones, 600 for the split by kind.
The decisive arms are checked (1) at 25,000 nodes, (2) in a direct match against the plain engine with that multiple of nodes, (3) by Stockfish 19 valuing the moves chosen on up to 10,000 positions of our games.

## Bars
- **PRIZE REAL**: at the plausible accuracy worth at least 2.0 times the nodes, lower end above 1.4, confirmed at 25,000 nodes (point at least 1.7).
- **NO LEAP**: the exact oracle (b) worth under 1.4 times (upper end under 1.7).
- **Otherwise** between: said with the accuracy at which 1.4 and 2 times are reached, and how far a real predictor is from it.
- **Where**: each kind alone at exact and at d' 2, and everything without that kind. A kind "holds the waste" if alone it gives a third or more of the whole in Elo, lower end above zero.

## Controls (if one fails the study is inconclusive until it is explained)
- d' 0: within 25 Elo of the plain engine. Shuffled (labels of other nodes, d' 2): must not gain (upper end under +15).
- Planted waste: 30% of the late moves (fixed by position) are reduced two plies less. Its price is measured against the plain engine; the oracle for reductions alone must win back at least half of it beyond what it gives the plain engine.

## Settled before the first oracle arm finished (10:45 UTC)
- **Scale**, 1,000 games each against the plain engine at 5,000 nodes: 1.4 times the nodes +110 [95, 125], 2 times +198 [182, 214], 2.8 times +261 [245, 279], 4 times +330 [311, 350], 8 times +420 [397, 445].
- **Plausible accuracy: d' 1.8.** From 2.9M logged decisions (800 positions, 2.5% of the late moves matter), fitted on half the games and read on the others: everything known at the node is worth d' 0.83 over the table, with the net's value after the move **1.41** (instant), with a 100-node search **2.16** (small search); middle 1.79.
- The fit used a third of the logged positions (the server ran out of memory with all). Arms run at d' 0, 1, 1.4, 1.8, 2.2 and 3 instead of 0 to 3 in the round steps written above, so that the three measured levels are played themselves.

## Shortened at 13:40 UTC (the server is promised to the next study at 17:00)
Known at that moment: exact (b) +163 [131, 197] (300 games), d' 0 -23 [-45, -1] (400), shuffled -920 (200), d' 1.8 mild +94, middle +99, strong +117 [87, 148] (300 each), hindsight (a) +417 [375, 468] (300), exact without depth limits stopped after 186 games by the clock, unread: +188 [148, 234].
Left: each kind alone at d' 1.8 with the strong use (also the reduction of first moves, the largest difference between (a) and (b)), the planted waste, and d' 1.8 at 25,000 nodes. 200 to 220 games an arm, hard end 16:50 UTC.
Dropped: the curve over the other accuracies (1, 1.4, 2.2, 3), the second family of real signals, the separate openings for the final figure, exact kinds alone, leaving kinds out, Stockfish on the chosen moves. So the strength of use was chosen on the same games that give the figure for d' 1.8: slightly flattering. This means the bars for PRIZE REAL and NO LEAP are judged with fewer games than promised.
