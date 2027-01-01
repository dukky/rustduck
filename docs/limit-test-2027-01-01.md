# Limit test: how much smaller could our search tree be? (1 January 2027)

Research branch `limit-test-0101`, never merged. Hooks in `src/limit.rs` (cargo feature `limit`; without it the engine is main, bench 134095), tools in `research/limit-test-0101/`.

## Answer (1 January, 13:56 UTC; games stopped early, the server was needed)
**Between the bars.** Perfect yes/no answers on every move, in today's rule forms, are worth 1.7 times the nodes [1.5, 2.0] at 5,000 nodes a move; at the plausible accuracy 1.4 times [1.3, 1.6]. Nearly all of the latter comes with one decision: which moves to skip, and which pruned moves to keep.

| arm, 5,000 counted nodes, against the plain engine | games | Elo, 95% by pair | times the nodes |
|---|---|---|---|
| (a) hindsight: everything, first moves and root too | 300 | +417 [375, 468] | 7.8 |
| (b) exact, today's rule forms | 300 | +163 [131, 197] | 1.73 [1.53, 1.99] |
| (b) without depth limits, stopped at 186 | 186 | +188 [148, 234] | 1.9 [1.6, 2.4] |
| (c) d' 1.8: strong / middle / mild use | 300 each | **+117 [87, 148]** / +99 / +94 | **1.44 [1.31, 1.63]** / 1.35 / 1.33 |
| d' 1.8, skipping and rescuing alone | 220 | **+131 [100, 164]** | 1.52 [1.36, 1.74] |
| order alone | 220 | +70 [39, 103] | 1.24 [1.13, 1.37] |
| reductions alone | 220 | +54 [25, 84] | 1.18 [1.08, 1.30] |
| captures in quiescence alone (stopped) | 214 | +18 [-13, 49] | 1.06 [0.96, 1.16] |
| reducing first moves alone (new form) | 220 | -5 [-40, 30] | 1.0 |
| control: d' 0 | 400 | -23 [-45, -1] | 0.93 |
| control: shuffled labels, d' 2 | 200 | -920 | - |
| planted waste, no oracle | 500 | -31 [-53, -9] | 0.91 |

- **Added 15:50 UTC, madrid, 25,000 nodes: skipping and rescuing alone at d' 1.8 is worth +117 [91, 145] (240 games), 1.75 times the nodes [1.5, 2.0]**; the scale there: 1.4 times +76 [57, 96], 2 times +142 [122, 163] (400 games each). So this prize does not shrink with depth up to here; at 5,000 it was 1.52 [1.36, 1.74]. The bar at 5,000 nodes stays missed.
- **Bars.** PRIZE REAL is missed: 2.0 times lies above the interval at the plausible accuracy. NO LEAP is not met: exact is over 1.4.
- **The kinds overlap**: alone they add up to far more than all together (+273 against +117). Together is not better than skipping alone. Skipping and rescuing were not separated.
- **Not measured**: re-searches, root, null move and ProbCut, singular alone; the other accuracies; 25,000 nodes; whether the oracle wins the planted waste back. So the planted control is unfinished, and the split by kind rests on the other two controls.
- The d' 0 control is inside its limit of 25 but slightly negative: drawing up the whole move list at once changes when quiet moves are scored (not proven to be the cause). If that is a cost of the instrument, the arms are up to 20 Elo better than shown; the plausible arm would then be about 1.6.
- The strong use is the best of three on the same games: slightly flattering. All answers look 2 plies deeper than the engine, also flattering. Self-play against the same engine.

**What a guide may cost.** From the logs: 1.77 move decisions for each counted node, but only 0.18 nodes with a move loop. Skipping is worth 1.52 times the nodes if free, so a guide eats the whole prize at 0.29 node-times a move, or 3 node-times for each node with a move loop. To keep half the Elo (1.22 times): 0.14 a move, or 1.4 for each such node, all moves together. One net evaluation for each move after
making it (the "instant" predictor, d' 1.41) is therefore too dear; one pass for the whole move list could be paid. Accuracy needed: d' 1.8 beside the table, that is ranking right above wrong in about 95% of pairs (the table alone 84%, everything known at the node 89%, with the net after the move 94%, with a 100-node search 98%).
At 55 Elo a doubling (the project's figure for longer games) 1.44 to 1.52 times is about +29 to +33 Elo if free, +16 after such costs; that the multiple holds at depth is an assumption.

**Still worth playing** (about 2.5 hours on one server of four cores): skipping alone at 25,000 nodes with its scale (35 minutes), everything at 25,000 (45), skipping without rescuing and the reverse, skipping at d' 1.4 and 0.8 (20), the planted waste (5), the four missing kinds (20). None can turn the verdict into PRIZE REAL, which already failed at 5,000 nodes; the first decides whether a guide for skipping is worth building at all.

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
