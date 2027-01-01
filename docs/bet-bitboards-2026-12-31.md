# What else can a 64-bit operation answer? The breadth of the bitboard bet (31 December 2026)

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
