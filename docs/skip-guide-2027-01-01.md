# A guide for which moves to skip (1 January 2027)

## Answer (1 January, evening)
**No leap, and not proven to gain anything on its own.** The best realistic guide is a sum of small tables. Free of time at 10,000 nodes it stands at +8.0 [-5, +21] (1,000 games), and it costs 10 to 12% of the time a node, about what it might bring. It has not been played at 25,000 nodes, at 100,000 or on the clock.

Two by-products are worth keeping:
- **Late skip** (`src/late.rs`, `LateSkip`, not played): four tables drop late moves that today's rules let through. Offline 10% of the cost of those moves goes for 1.0% of the good ones; nodes to depth 13 x0.90 [0.83, 0.98], time x0.92 [0.85, 1.00] (90 positions, `LateSkip` 390). Asking the tables costs nothing that we can measure (+0.1% [-0.2, +1.2]). Earlier savings of nodes at equal depth have often not become Elo, so only games can tell.
- **A lesson on labels**, below: count only moves that the engine's own search would confirm.

The sections below follow the order of the work; those up to "Changes after the review" use the first label, which was wrong for our purpose.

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

## Threshold table (10,000 nodes a move, one server, against the same binary with the guide off)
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
4. The cost table is now made from training games only. How much that moves the offline figures was not checked.
5. Speed: tables written out as code, nothing looked up twice, SEE left out between two squares they do not attack, the refutation dropped, the band above.

## The label was wrong, and the second fit (15:25 UTC)
The first guide gave +14.5 [-4, +33] (600 games), the same after the review's changes -6.7 [-22, +9] (782): about zero. New logs also ask the engine's own reduced search about each move:

| moves | matter | of these confirmed by our search | false alarm at a node that fails low |
|---|---|---|---|
| searched, depth 1 | 11.6% | 7.6% | 3.7% |
| dropped by move count, depth 1 | 2.13% | 0.91% | 0.95% |
| dropped by move count, depth 2 to 3 | 1.07% | 0.46% | 0.69% |
| dropped by futility, depth 2 to 3 | 0.10% | 0.04% | 0.08% |

(All shares are of all moves in the row.) Keeping a dropped move that truly matters brings nothing if the search then misses it, and it brings false alarms. Refitted on "matters AND our search confirms it": at main's cost good nodes lost x0.54 (first label x0.76), false alarms x1.06.

## Games at 10,000 nodes, time not charged, against the plain engine
| arm | games | Elo, 95% by pair |
|---|---|---|
| guide refitted, alone (226) | 1,000 | +8.0 [-5, +21] |
| survivors K, old gate, margin 15 | 800 | +16.5 [+2, +31] |
| guide as the gate of K | 800 | +23.5 [+8, +39] |
| guide replacing the rules, and K | 800 | +11.3 [-4, +27] |
| K and the guide's extra skips (260) | 800 | +29.2 [+15, +44] |

The last four share their openings; against K alone there: gate +7 +- 21, both -5 +- 21, extra skips +13 +- 20. Nothing is shown to add to K. One setting each, none chosen afterwards.
Time a node on the Mac: guide alone +10 to +12%, as the gate +25%, K with extra skips +23%, K alone +5 to +7%.

## A light gate for K, scored beside the one of keep-survivor-0101 (caaf166b)
Logs of the ungated K, each dropped quiet with K's own answer; right = survives the captures and beats alpha 2 plies deeper. Read on a fifth of the games, kept out of the fit (7,132 right survivors in all games). Share of the dropped quiets that must pass for so many right ones kept (passes stand for questions):

| gate | 34% | 42% | 50% | 60% | false alarms per right one at 4% passed |
|---|---|---|---|---|---|
| old gate (static + gained) | 4.44 | 6.40 | 9.28 | 14.34 | 0.66 |
| caaf166b, its formula with the exchange test | 2.62 | 3.84 | 5.40 | 8.11 | 0.72 |
| light tables (`SurvLight`) | 2.69 | 4.23 | 5.81 | 8.56 | 0.62 |
| light tables and exchange test | 2.43 | 3.80 | 5.04 | 7.59 | 0.64 |
| the same and new victims, not built | 1.82 | 2.82 | 4.27 | 6.33 | 0.65 |

- **The light gate misses the 20% agreed beforehand**: +10% questions without the exchange test at 42% kept, -1% with it. caaf166b keeps its gate. As set (margin 10) it passes 4.3% and keeps 45%.
- With new victims as a further table it would need 21 to 31% fewer. That form was one of three tried on these held-out games, was not built, and would save little: questions are about 2% of the time a node. An idea for a later tune of K, not a branch now.
- The new-victim term of caaf166b is scored here with this study's own, slightly different fact.

## Not done
The fair shuffled control was never played (`Guide` 3, `LateDeal` 1 are built). Mates (187 won positions, nodes until one is seen): LateSkip=390 nodes x0.93 [0.86, 1.01], not found 1, over 5 times as many 2, under a fifth 2; LateSkip=342 nodes x0.95 [0.87, 1.04], not found 0, over 5 times as many 3, under a fifth 4. The same test was not run for the guide after its checks were exempted. Also open: the split by threshold, 25,000 and 100,000 nodes, the clock.
