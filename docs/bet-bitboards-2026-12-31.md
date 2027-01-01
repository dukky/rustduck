# What else can a 64-bit operation answer? The breadth of the bitboard bet (31 December 2026)

## Answer (1 January 2027, 07:50 UTC)
**No leap. Sixteen uses got a first test; circuits often know a little that the engine's cheap signals do not, but none turned that into clear Elo. The one thing that plays better is something simpler, which a control found: today's move order lacks a fixed preference for squares by kind of piece, worth about +6 at 25,000 nodes a move.**

Data: 12,000 games of our own, one 100,000-node search each, decisions logged with their truth from a private search. Information = loss taken off beyond trees on all cheap signals, held-out games, 95% by game. Planted gates were found (86% or more) and shuffled literals gave about nothing, except where said.

| use | circuits beyond Cheap | all literals in trees | the use's own number | verdict |
|---|---|---|---|---|
| 1 order of quiets | +2.6% [2.4, 2.7]; **beyond today's own sum +9.0% [8.7, 9.3]** | +4.0% | quiets tried before the cut 1.79 to 1.58; today 3.16; with 32 gates on today's sum 1.85 | **marginal**; games below |
| 2 late quiets to spare | +0.8% [0.6, 1.1] | +1.9% [1.5, 2.3] | no more misses caught; in reductions +11.6 [-8, +31] and +1.5 [-12, +15] | marginal, weak |
| 3 quiets to drop | -0.1% | +0.2% [-0.2, +0.6] | 74% droppable with or without | **closed** |
| 4 first guess for an empty history entry | +1.8% [0.8, 2.7] | +2.9% [1.9, 3.8] | | marginal; became the square preference |
| 5 captures in quiescence | +5.9% [5.6, 6.1] | +8.1% | droppable at 1% lost 24.9 to 28.0%; played -10.8 [-30, +8], -8.5 [-27, +10] | passes offline, no gain seen in play |
| 6 policy | +5.6% [5.4, 5.9] | +8.0% | right first time 18.7 to 21.8%, 23.8% at most | closed as a replacement for the net (not compared on the same positions) |
| 7 quiet killer blow | +1.0% [0.7, 1.1] | +2.1% [1.7, 2.5] | the likeliest 10% of nodes hold 13% of the possible gain, with cheap signals 11% | marginal, weak |
| 8 static cut safe? | +2.8% [2.1, 3.4] (24 gates) | +2.3% | | marginal |
| 9 quiet enough to stand pat | +20% [18, 22] | +5% (counts only) | droppable at 1% lost 10 to 23% | passes offline; listing captures is 8% of all time, so at most about 1% speed; not played |
| 10 verdict turns two plies later | +0.1% [-0.1, +0.3] | -0.8% | played +0.8 and -13 | **closed** |
| 11 wrong null-move cut | families +5.5% [3.2, 8.0], 8 gates +3.2% [0.6, 5.8] | +2.5% | 2.8% of these cuts are wrong | marginal |
| 12 error of the value, quiet nodes (a key for corrections was not tried) | +1.7% [1.1, 2.3] | -0.3% | played **-13.7 [-24, -3]**, its control -18.5 | closed in this form |
| 13 filter before the net | +8.2% [7.7, 8.7] | +8.0% | net calls saved at 0.5% wrong 22.4 to 27.4% | **passes offline, not played**; an earlier lazy evaluation that saved as much with more errors lost 10.5 on the clock |
| 14 pawn structure | 0.0% [-0.6, +0.6], best count +0.4% | 0.0% [-0.6, +0.5] | | **closed** as an addition read after the net; says nothing about trained inputs |
| 15 draws | one family +5.0% [2.5, 8.0] | +1.3% [-2, +5] | shuffled +3.2%: the control is not quiet, planted gate found only to 33 to 73% | inconclusive: 3,000 games are too few |
| 16 evaluation of bits alone | error against the net 35% under material (64 gates) | 36% | our hand-written evaluation: 30%, 36% with the number of men | **closed** for play: as good as the old hand-written one, and a free evaluation at most doubles the card's speed |

17 (several boards at once), timed: 64 three-input gates for 8 boards 28 to 37 ns with AVX-512, 60 to 106 ns with AVX2 split into two-input steps. 18 and 19 need a trained net, 20 has nothing to gain: **not testable now**. 21 to 24 and 26 were not started. 25 (the last move as a literal) is inside 1: "the man that the last move attacks" is the strongest literal there.

**Order in play** (25,000 nodes a move, our builds, openings not used for choosing, over today's engine):

| order | Elo | games |
|---|---|---|
| 32 gates | +8.6 [-1.6, +18.8], then +12.4 [+5.4, +19.4] | 1,500 + 3,000 |
| 32 gates, chance over price | +8.8 [-2.1, +19.7], then +8.1 [+2.0, +14.3] | 1,500 + 4,150 |
| control: gates from other positions | +19.9 [+9.6, +30.3], then +5.8 [-0.3, +11.8] | 1,500 + 4,200 |
| **squares and kind of piece only** (a table) | +6.9 [+0.7, +13.1]; second server -1.7 [-17.6, +14.1] | 4,200 + 600 |
| control: today's sum refitted | +0.9 [-9.4, +11.2] | 1,500 |
| at 100,000 nodes: the control; the table | +17.6 [+3.9, +31.4]; -6.9 [-19.6, +5.7] | 750 each |

- On the same openings the real gates are +5.7 +-10.0 over the table and +7.3 +-9.8 over the control: **what they know about the board is not shown to be worth anything**, although offline they order far better (40% fewer quiets tried, the table 11%). The bar (+8, lower end above 0, better than both controls) is not met: marginal.
- The table alone is under its bar too (+6.9 instead of +8): a small, probably real, free gain, for the next bundle. `table.py` prints it. At 100,000 nodes not resolved (the two together about +5 +-9).
- Nodes to depth 13: gates +5.3% [+0.9, +9.7], table -2.1% [-6.0, +2.2]. Judged moves (3,500 positions): +0.015 [-0.084, +0.123] hundredths of a point, too blunt.
- Gates order active moves first (safe checks, escapes); those cost more nodes, and at nodes where nothing cuts they are then reduced less.

**Price of the written-out order circuit** (32 gates, 43 additions, both sides' attack sets included): 54 to 84 ns with AVX-512, 71 to 130 ns with AVX2 on the same chip; adding a weight to the scores of 64 squares is one instruction with AVX-512. Needed at about a tenth of the nodes, so about 1% of time by calculation. The measurement inside the engine was spoiled when the games worker started again and settles nothing.

**How circuits were best found:** choosing gates one by one beat gates trained by gradient (64 gates: 2.6% against 1.5%; 384 + 192 soft gates as trained 1.7%). Eight families of eight (same table, eight lanes, 64 answers) did no better than eight free gates: 1.1 against 1.35% for 1, 12.6 against 14.6% for 9, but 5.5 against 3.2% for 11. So there is no case for the families.

**For bet 5 and the inputs through one blocker:** the gates that explain the net's remaining error on quiet nodes are a man of ours standing between our line piece and their king or queen (a discovered attack in hand), a man of theirs pinned to the king, and a passed pawn on the sixth rank. The first two are facts "through a blocker".

**What deserves more:** the table in the next bundle (no agent needed). The filter before the net: one server-day, timed games, odds 15% of +3. Use 26, rules changed at random and judged by games on the card, was not killed and is the right answer to tonight's lesson: every offline label misled us again, and a control beat the thing it controlled. No card night for anything else here.

**Deviations:** the first runs of 8 to 11 were void (below); `first` ran on 1,600 games only; the 3,000 games of `d-o32` and the last 4,150 of `d-price1` were added after the confirming round; for about an hour the development server ran three light threads instead of two.

One AND, OR, XOR or shift answers a yes-no question for all 64 squares in under a nanosecond and touches no memory. [Bet 5](https://github.com/dukky/rustduck/blob/bet-destinations-1231/docs/bet-destinations-2026-12-31.md) asks whether such masks can teach the evaluation net something.
This study looks for every *other* use. **Uses, rules and bars below were written before any number was seen.**

# Rules fixed beforehand

## The uses
Each: what the circuit answers / who uses the answer / what it replaces or adds. "T" = tested tonight with the data set named, "P" = priced or reasoned only, "-" = later.

**Moves (one mask scores all target squares at once)**
1. T:M **Quiet order.** Which quiet move will cut here / the move picker / added to history, or in its place where history is empty.
2. T:M **Late quiets that deserve no reduction** (only misses of 50 centipawns or more: the only kind for which our earlier study left a door open) / the reduction rule / one more term.
3. T:M **Late quiets that nobody need look at** / move-count pruning / a set to drop at once with one AND-NOT.
4. T:M **First guess for a history entry never written** / history tables / starts from a circuit, not from zero.
5. T:C **Captures in quiescence that will not lift alpha** / quiescence / added to exchange value and capture history.
6. T:P **Policy for the Monte Carlo engine or for a node without a hash move** / child priors / in place of a net call of 17 microseconds.
7. T:V **Is there a quiet killer blow** (fork, safe check, discovered attack) where the value stays just under beta / stand pat in quiescence / looks at that one move. Cuts missed today are worth +130 if known.

**Positions**
8. T:V **Is this static cut safe** / stand pat over beta, reverse futility / a wider margin when the circuit says no.
9. T:V **Quiet enough to stand pat** (will quiescence change the value) / quiescence / skips the list of captures.
10. T:N **Will two more plies turn this verdict round** / extensions and reductions, king danger included / one ply more.
11. T:N **Is a null-move cut wrong** (zugzwang, forced replies) / null move / no cut.
12. T:V **A position's signature for correction history**: 10 to 14 circuit bits as a table key / corrections / a sixth key.
13. T:V **First filter before the net**: is the value surely over or under beta / the two cuts / saves the net call.
14. T:V **Pawn structure without memory**: value error explained by pawn circuits / the net / in place of pawn-pair rows that cost 8% time.
15. T:G **Draws and fortresses**: a side is ahead, will it still be drawn / value scaling / replaces today's fixed scaling.
16. T:V **A whole evaluation of bits** for a graphics card / our card search / in place of the net's memory traffic. Positions a second are priced, accuracy measured.

**Machinery**
17. P **Several boards at once**: 4 or 8 positions in one 256- or 512-bit register, bit-sliced / data tools, leaves of the Monte Carlo engine / throughput. Timed.
18. P **Relation rows by masks**: skip rows whose relation a circuit calls unimportant / the net's attack rows / a third of the evaluation's time. Needs a trained net; only the share of rows is counted.
19. P **Piece states as bit planes** (pinned, overloaded, busy) computed for all pieces at once / rows of the net / `piece-states-1231` decides if the states are worth having; here only the price in nanoseconds.
20. P **When to think**: is the root sharp / the clock / at the root a microsecond is free, so cheapness is worth nothing there; nothing for a circuit to add over a net.
21. - **Endgame rules found by search over circuits** against tablebases (rook against pawn, wrong bishop) / value scaling / a few hundred bytes for a table of megabytes.
22. - **Mate threats**: does the enemy threaten mate in one, for all his moves at once / extensions, quiescence / today unseen until a ply later.
23. - **A sieve for training data**: throw out positions a circuit calls noisy / the data pipeline / the capture filter.
24. - **Compact hash of plans**: moves that keep all listed masks unchanged do not matter / transpositions between near-equal positions / wild.
25. T:M **Wild: the reply mask.** Circuits that also see the last move (its square, what it attacks, what it left) are a continuation history without a table / order / needs no warming up.
26. - **Wild: evolve the search's own rules as circuits on the card**, thousands of games as the judge / reductions / no offline label at all, which is where offline rules failed.

## Data (own searches only)
Games of our own datagen at 5,000 nodes a move, new seed. One root a game; everything split by game: 70% fit, 10% tune, 20% test. Each root is searched with 100,000 nodes with empty tables; nodes are sampled by a hash of the position, so not by anything a circuit sees. Truth comes from a second, private engine state that does not touch the search:
- **M** null-window nodes, depth 2 to 7, at the moment when the hash move and good captures have failed: every remaining quiet, searched alone at full depth less one: does it reach beta; does it pass beta by 50.
- **C** captures made in quiescence: did the score pass alpha (from the tree itself).
- **V** stand pat and reverse futility nodes: value, threshold, values one and two plies earlier; truth = a search of 2,000 nodes; also the quiescence value.
- **N** null-window nodes, depth 2 to 7: the verdict, how it came about, and the verdict of a search two plies deeper.
- **P** positions from games, the move a 2,000-node search chooses, all legal moves.
- **G** game positions with 10 men or fewer, one side ahead by 100 to 600 centipawns, and the game's result.

## Learning, the same for all
- **Literals:** about 80 masks a side: reach by kind of piece, twice reached, men by kind, pawn spans, passed pawns, open lines of the king, squares from which a knight, bishop or rook hits king, queen, rook or an unguarded man, pinned men, men under attack by lesser ones, ranks, centre, edge, the last move's square and what that piece attacks.
- **Cheap:** gradient-boosted trees on everything cheap that the engine knows there today (histories, exchange value, checks, value against threshold, depth, node type, material). This, not the engine's rule, is the rival.
- **Circ-n:** Cheap plus n ANDs of up to four literals, chosen one by one, linear sum. n = 8, 24, 64. About 2 to 5 operations each.
- **Ceiling:** trees on Cheap and all literals together: what any circuit of this vocabulary could give.
- **Soft gates** (on M only): layers of two-input tables trained by gradient, then made hard, against the greedy choice at an equal number of gates.
- **Shuffled:** the same whole procedure, the literals taken from another position of the same phase and depth. Must give nothing.
- **Planted:** labels in which a hidden AND of three literals moves the log odds by 1. At least half of the possible gain must be found, or the verdict is "inconclusive".

## Made for the machine (from the owner, 21:00 UTC, before any result)
We will nearly always run AVX2 (4 boards a register) or AVX-512 (8), so the search for circuits knows that; nothing is vectorised afterwards.
- **The basic gate is any function of three inputs** (VPTERNLOG), not an AND: for three literals the best of the 256 tables is found exactly (sort the eight cells by gradient, cut once). This takes the place of the ANDs above. A gate may take earlier gates as inputs, at most three layers.
- **Families:** besides free gates, an arm `Circ-fam` chooses gates that are the *same* table for eight lanes (six kinds of piece and two unions, or both sides by four kinds, or eight neighbours), each lane with its own weight. 64 answers = 8 instructions. Compared with free gates at an equal number of answers and at an equal number of instructions.
- **Report** gates, layers, and measured nanoseconds for AVX-512 (Zen 5) and AVX2 (each three-input gate split into two-input ones) side by side: alone at full throughput, one after the other (each result needed by the next), and inside the engine with the clock's change included. NEON: counted only, unless the laptop is free.
- Shifts by one amount a lane, VPOPCNTQ for counts (AVX2: byte tables), GFNI or VPSHUFB for turning boards.

## Bars
Information = how much of Cheap's held-out log loss (or squared error) goes away; 95% intervals by root or game.
- **PASS (offline):** Circ-64 takes off at least 3%, lower end 1.5, at least three times Shuffled; **and** the use's own number is at least 10% better than Cheap at an equal rate of the other error (1: mean number of quiets tried before the cutting one; 2: misses caught when 10% of late quiets are spared; 3: quiets dropped at 1% of good ones lost; 5: captures skipped at 1% of good ones lost; 7, 8: cost of wrong cuts at an equal number of cuts; 9: calls saved at equal cost; 10, 11: turned verdicts caught at 5% of nodes; 13: net calls saved at 0.5% wrong decisions; 15: Brier score).
- **CLOSED:** even the Ceiling's upper end is under 1.5%, plant found, shuffle quiet; or the use is already worthless with perfect knowledge.
- **MARGINAL:** all between.
- 6 and 16 have no Cheap rival and are judged on accuracy for the price: 6 against the policy net's level on the same positions if it can be had, else against captures-first plus piece-square rates; 16 against piece-square tables and our hand-written evaluation.

**In the engine,** the best two or three only: written out as Rust operations, time a node measured. Then nodes to depth 13 on 400 positions; the chosen move at 25,000 nodes judged by a 1,000,000-node search of our own; then games between our own builds at 25,000 nodes a move.
Supported: at least +8 with the lower end above 0. Closed: upper end under +5. Our lesson is that rules that look better offline play badly, so the offline table only chooses, it never recommends a merge.

## Notes while working
- 21:50 UTC: the first runs of the position tasks (8 to 11) are void: the choice of gates did not centre the gradient, and the planted gate was not found (9 to 23%). Repaired (92% found on use 10), all position tasks run again. The move tasks were not touched by the fault (planted gate 94% found).
- Shuffled gave a gain for quiet order at first: the literals that never change (ranks, edge) told it plain square values. The squares are now part of Cheap; Shuffled is quiet since.
- A second rival for use 1, since trees with the exchange value of every quiet are dearer than what the engine reads today: `e` = today's own sum of tables, refitted, with gates that read one square only (one instruction adds a weight to 64 squares).
- 1 January, 03:55 UTC, before any confirming game: first round (14 arms, 400 to 450 games each at 25,000 nodes) read. By the rule only the best go on, on openings that no first round played (`c-` arms): the order by 32 gates at all nodes (+30 [+10, +50]) and the order by chance over price (+12; on the other server +19 [+5, +33] with an earlier circuit). Controls beside them: gates learned from other positions (+16 [-4, +35] in the first round!) and the refitted sum without gates. **Supported means: +8 or more with the lower end above 0 over today's engine, and better than both controls by point; the gates get credit only for what lies above the controls.**
- New arm, written now: the predicted error of the value on quiet nodes only (`c-res`), against the same from other positions (`c-resshuf`). The first form, learned on all nodes, lost 138 and 151 Elo: it pays for captures that quiescence makes anyway.
- 1 January, 05:35 UTC: **the control wins.** `c-shuf-all`, gates learned from *other* positions, +21 [+10, +32] (1,400 games, fresh openings), +16 in the first round; the real gates +7 [-3, +18]. What such gates can still know is which squares each kind of piece likes (ranks, centre, kind of mover are not shuffled). So the order lacks a plain square prior. Since this was found by looking, it needs its own test on openings not seen yet (`d-` arms, fixed now): the same file again, and a clean version `d-psq` fitted with nothing but ranks, files, centre, colour and kind of mover; both at 25,000 nodes, the first also at 100,000 nodes, where histories are better filled.
  Bar: +8 with the lower end above 0 in the new games alone.
