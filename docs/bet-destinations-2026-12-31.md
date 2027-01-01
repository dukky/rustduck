# Can whole-board masks over empty squares teach the net something? (31 December 2026)

Bet 5, "learn on destinations", from [the note on where search pays](where-search-pays-2026-12-31.md). **The rules below were written before any number was seen.**

# Changes before any result (31 December, 20:20 UTC)

The owner passed on the author's own text. Two questions are kept apart; a "no" to the first does not close the second.

**Question 1 (the main one): learned combinations on top of today's net.** The family must be deep enough for four examples: a knight's future outpost, a protected check, an invasion square held by an overloaded guard, an escape square lost after a small pawn move. ANDs of two to four literals are not. So:
- New literals: squares that X's (Y's) pawns would attack after one push; squares that Y (X) holds only through an overloaded piece (it alone guards two or more attacked duties: men, or squares by the king).
- New arm **`deep`**: an AND may also take a *transformed* earlier mask, plain or negated: one step up, down, sideways, one king step, one knight step; the mask inside may hold another one, so up to three layers. (Outpost in two moves: the knight step of [knight reaches it, empty, not attacked], no pawn of theirs can ever attack it, a pawn of ours guards it.)
- `deep` takes the place of `learn` in the bar, and `broken` is chosen from the same deep family. `mob` (one literal), `learn` (one layer of ANDs) and `deep` stand beside one another at 24 combinations each: that is the gain that comes with depth. Depth counts as useful if `deep` beats `learn` with the lower end above 0.

**Question 2: a bitboard net by itself, as far as time is left.** Circuits chosen in the same way but on top of material alone (piece values by phase), with the layer of 32: 12, 24, 48 and 96 combinations. Beside them, on the same positions with the same number of steps, plain piece-square nets with 16, 64 and 256 columns; today's net; the net before attack inputs; the hand-written evaluation. Losses on T and J; nanoseconds measured, or counted from operations where no code exists.
Bar: worth a training run of its own if at about equal nanoseconds a circuit has a lower loss on T than the piece-square net of that cost, for at least two sizes, **and** the line of log loss (above today's net) against log cost reaches the old net within today's cost of an evaluation. Otherwise: not supported by this pilot, which is not the same as closed, since greedy choice is weaker than training by gradient.

**Three verdicts (20:27 UTC, still before any result; asked for by the owner for all bets).** PASS: the bar. CLOSED: the upper end below 1% beyond the base, both instrument checks passed. MARGINAL: all between. A readout chosen greedily on a frozen net understates what a net trained with the masks could draw from them, so 1 to 3% that clearly beats `mob` and `broken` is marginal and leads to the design of a training arm at one tenth of the full scale, not to a close. This replaces the line "Closed" below.

**The machine (20:33 UTC; no gain of any arm had been looked at).** From the owner: vectors, not single 64-bit words. So the budget is counted in *boards*, 48 a set (24 combinations, two sides): 6 registers of AVX-512, 12 of AVX2, 24 of NEON, and 288 counts. A second way to spend it:
- New arm **`wide`**: 6 *families* instead of 24 single questions. A family is one combination with a wild literal that stands for knight, bishop, rook and queen in turn, for both sides: eight boards in one register, the same gates for all. Up to three layers as in `deep`. Its control is `brokenwide`.
- The bar is judged on whichever of `deep` and `wide` is better on *tune*, against its own broken control.
- Gates: AND with negations is enough for the choice, because the readout is linear in the counts and count(A or B) = count(A) + count(B) - count(A and B). When compiled, two of them make one three-input instruction (VPTERNLOG) on AVX-512. Gates **and** longest chain are reported for each set; prices are measured in the engine, on AVX-512 only if such a machine is granted.

**Changed after a first look at four arms (20:41 UTC).** `mob`, `fixed` and two of `rand` had been fitted and looked at; `deep`, `wide`, `learn`, the broken controls, the old net and the plant had not. Each arm's small layer was trained apart from the base's, and the noise between two such trainings (0.1% on T, up to 0.7% on J) was larger than the gains, some of which came out negative. So the base is now fitted once, and every arm is fitted to what the base leaves, by the same two readouts. All arms are fitted again in this way. Bars unchanged.

**Changed after a second look at the same four kinds of arm (21:02 UTC), before `deep`, `wide`, `learn`, the broken controls, the old net and the plant.** Fitted on both sources, `mob`, `fixed` and `rand` alike took 0.5% [0.4, 0.6] off the error on held-out *own* games, nothing on Lc0's and nothing on the judged positions. Our own stored labels were made by older nets, and this gain is most likely the older nets' habits, not chess. So everything is now fitted and tuned on Lc0's labels alone, with three times as many of those positions (about 3.5 million); own games stay as a test. All arms again, bars unchanged; "both sources" on T now asks that own games do not get worse.

**The readout is blind: second instrument check failed (21:25 UTC).** Attacks on men by kind of attacker, victim and region, added afterwards to the *old* net (no attack inputs), took 0.16% [-0.03, 0.38] off its error on J and 0.12% on T, where really training with attack inputs takes 18% and 8.5%. The rule asked for 3%. So nothing measured with a readout on a frozen net can close (or pass) question 1. The learned arms had not been seen; the readout runs are stopped.

**New instrument, fixed before its first result: small nets trained *with* the masks.** On the processor, one thread is enough: accumulator of 128 columns with 8 king blocks and mirrored files, products of halves, 8 sets of 16-32-1 as in the engine; the counts enter the first small layer, exactly where they would in the engine. About 25 million Lc0 positions (January 2024), two passes, score as the label, same batches for all arms of a seed, two seeds. Test: 400,000 positions from blocks of the file that are not trained on, positions shared with them removed from training; J and N as before.
- Arms: `pst` pieces only; `rel` with today's 75,040 relation rows; `rel+mob`, `rel+fixed`, `rel+deep`, `rel+wide`, and `rel+broken` (the `deep` and `wide` masks with every literal's squares shuffled within regions). For question 2: `mob`, `fixed`, `deep`, `wide` without relations, and `pst`, `rel` at other widths.
- The learned circuits are chosen as before, but on what the small `rel` net leaves, on training positions.
- *It can see* if `rel` beats `pst` by at least 8% on J (lower end 4) and 3% on T. The yardstick is this **relation step** on T, which was worth 56 to 80 Elo at fixed nodes in real nets.
- **PASS:** the better learned arm over `rel` gains at least 20% of the relation step on T (lower end above 10%), at least 1.5 times what `mob` gains, more than `broken` with the lower end above 0, and is not worse on J. **CLOSED:** the upper end on T below 10% of the step (about 6 to 8 Elo before the cost in time) and J's estimate under 2%. **MARGINAL:** between.

**How the small nets are trained (21:50 UTC; only `pst` and half of a `rel` had been seen: at half way `rel` was 2.3% ahead on T, after lying behind at a quarter).** Many new rows learning at once throw a young net back, so arms are not trained from nothing. Each seed trains one `rel` and one `pst` net from nothing (two passes); then **all arms go on from that `rel` net**, their counts starting at weight zero, for one more pass of 20 million positions in another order, half the learning rate, everything trainable. `rel` going on alone is the base. The relation step is `pst` against `rel`, both gone on. This is also how an input would be added to the shipped net.

**First result of the small nets, and a third instrument (22:19 UTC, no arm with masks seen).** The `rel` net from nothing beats `pst` by 1.8% [1.2, 2.3] on T, 0 on J, 8.8% on N: 40 million positions are too few for 75,000 rows. Such young nets favour whatever is quick to learn, and counts are quicker than rows; so they can say *no* fairly, but a yes from them is only a hint. Therefore also **`head`: the shipped net itself**, its small layers (all 139,000 weights) trained on with the counts as further inputs of the first one, everything below unchanged; 6 million Lc0 positions, two passes; base = the same training without counts. This lets a count act on each of the 16 neurons and with all 1,024 products, which the earlier readout could not. It cannot rearrange the rows below, so it still understates.
- *It can see* if a planted mask (hidden, 3 hundredths of a logit a square) is found by at least half with `deep` and clearly less with its broken twin.
- Bars for `head`: PASS at 1.5% off the base's error on T and on J's quiet positions, lower ends above 0.7 and 0, at least 1.5 times `mob`, above `broken`. CLOSED needs both instruments: here the upper end on T under 0.5%, there under 10% of the relation step. Everything else MARGINAL.

*For `head` (22:40 UTC, after seeing `mob` and `fixed` in it, before any learned set, broken set or plant):* the learned sets are chosen on what the shipped net itself, trained on, leaves (`sdeep`, 24 combinations; `swide`, 6 families). A first run of three arms had started from a wrong scale and without the output biases; it was thrown away unread.

*For the small nets (1 January, 00:00 UTC, no arm with masks seen in them):* they use the same two learned sets as `head` (`sdeep`, `swide`), chosen on what the shipped net leaves. A second choice on the small net's remainder would have cost two more hours.

**Ceiling arm added (1 January, 00:20 UTC), after seeing that the learned sets gain nothing in `head`.** `sdeep` and `swide` promised 0.56% and 0.45% on the positions they were chosen on and gave 0.00% on others, less than the library written by hand (+0.04%): the greedy choice followed noise. That could be the fault of the choice, not of the masks. So `many`: all 37 literals, the library, and 250 random combinations of up to three layers, together over 300 combinations or 3,700 counts, offered to the small layers all at once, on three times as many positions (18 million), for training by gradient to take what it likes; twin: `brokenmany`. No set of 24 out of these can be worth more than all of them, so the bars of `head` are applied to `many`. It is a ceiling, not a design.

*`many` as first built was no ceiling (00:40 UTC):* 478,000 further weights learned noise and made the net 0.5% worse. Now the counts' weights are shared by the eight sets of layers (60,000), and what counts is `many` against `brokenmany`, which pays the same price for its weights.

# Rules fixed beforehand

**The idea.** From the attack sets that the relation inputs already hold, make masks such as "a knight of ours reaches it, no pawn of theirs guards it, it is empty" for all 64 squares at once. Count the squares by region. Feed the counts to the small layers. No table, no memory traffic.

**Literals**, for a side X against Y, board turned so that X moves up: reach of X's pawns, knights, bishops, rooks, queens, king, minor pieces, all, squares reached at least twice; the same for Y; empty; X's and Y's men; X's and Y's pawns; squares that X's (Y's) pawns can attack now or after advancing; squares from which a knight, bishop, rook would check Y's king; the open board rays of Y's king; the way in front of X's (Y's) passed pawns; files without X's (Y's) pawns. Each also negated.
**Combination:** the AND of two to four literals (one for mobility). It is worked out for both sides. **Regions**, disjoint: within two squares of Y's king; within two of X's king; else far half or near half, centre files c-f or outer files. So a combination costs two masks and twelve counts.

## 1. Cost

A shadow path in the engine works out 24 combinations, their 288 counts and the product with 16 dummy rows of weights at every evaluation of the net, and throws the result away. Bench nodes unchanged. Interleaved runs with the same binary's path switched off by a build constant; AVX2. Also 12 combinations. A set that costs over 5% of the time is too dear; then the size that fits 3% is named.

## 2. Information

- **Fitting data:** about 2 million of our own positions (5,000-node labels) and 2 million of Lc0's (January 2024), sampled over whole games, not in check. Split by game 80 / 10 / 10 into fit, tune, test; a position that stands in two parts leaves the later ones. No validation set, no March 2024, no `ls910`; the judged positions are taken out.
- **What is fitted:** expected score = sigmoid(k v + d), v the value of today's net, k by source, d the readout. Target: the label's score alone (the game's result is mostly noise); the mixture that the net trains on is the check.
- **Base:** a readout that sees v, the number of pieces and the phase only. It takes out a wrong scale. Every gain is counted beyond this base.
- **Readouts,** the same for all arms: (a) linear with each count also times the phase, ridge; (b) a layer of 32 on counts, v and phase. For each arm the one that is better on *tune* is used.
- **Arms, 24 combinations each:** `mob` reach by kind (six kinds, all, twice; the plain counts, 8 combinations); `fixed` a library written by hand; `rand` untrained random combinations, five draws; `learn` chosen one after the other from many thousands of random ones and changes of those already chosen, on fit data only; `broken` the same choice and fit, but in each position each literal's squares are shuffled on their own within each region, so that all counts stay and only the coincidence is lost.
- **Judged on:** (J) the 10,000 quiet positions of `net-gain-1229` with deep values of two outside engines; that sample is the yardstick M0. Quiet and tactical apart: tactical means that something can be won at once by a simple exchange. (N) its 31,446 nodes of the search tree, second. (T) the test games of the fitting data, by source. Errors after the best single scale, as M0 does. 95% intervals: bootstrap by position on J, by opening on N, by game on T.

**Can the instrument see at all?** Two checks, both required for a verdict of "closed":
1. *Planted:* the count of one hidden combination, sized to 5% of today's error on J, is added to the truth of every set. `learn` must find at least half of it; `broken` clearly less.
2. *Known real gain:* the net before the attack inputs (commit 6294d947) has 18% more error on J. The same readout with plain counts of attacked men by kind (`rel`, the relation inputs in small) must take at least 3% off the *old* net's error, lower end above 1. If it cannot, a readout added afterwards cannot stand for a trained input, and a "no" says only that this instrument did not find it.

**Bar for passing:** `learn` takes at least 3% off today's error on J's quiet positions, lower end above 1.5; at least twice what `mob` takes; at least 1.5 points more than `broken`, lower end of the difference above 0; and the same sign on T for both sources.
**Closed:** `learn` under 3% with the upper end under 5, both instrument checks passed. Between: said as it is.
A percent here is not turned into Elo: closeness to deep searches has foretold Elo badly (two-net means 4% and 9% closer both gained 15).

## 3. After a pass only

At fixed nodes, the readout added to the engine's value, against the same with `broken`; bar +20 with the lower end above 0 over today's engine and over `broken`. And a design for the trainer with card-hours and odds.
