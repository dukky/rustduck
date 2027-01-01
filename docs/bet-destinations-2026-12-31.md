# Can whole-board masks over empty squares teach the net something? (31 December 2026, ended 1 January)

Bet 5, "learn on destinations", from [the note on where search pays](where-search-pays-2026-12-31.md).

## Answer

**Not our net. A full-size net already knows what such masks say; a tiny one does not.**

1. **On top of today's net: no.** Learned circuits take **0.00% [-0.02, +0.02]** off the shipped net's error, a library written by hand 0.04% [0.00, 0.08], 311 circuits at once 0.17 points more than their twins with broken alignment. A planted mask worth 0.91% was found to 0.83%.
2. **In place of the attack relations: no.** On our full net from before attack inputs, 24 masks recover **3% [3, 4]** of the step that relations brought (8.8% less error), on judged quiet positions 3% [2, 4] of 18%. The bar for closing was an upper end of 25%.
3. **In a tiny net they are strong.** With 128 columns, 24 masks take **7.4%** [7.1, 7.7] off the error, relations after equal training 2.5%, broken alignment 0.8%. **By themselves** (no piece-square net at all) 24 circuits are as good as a piece-square net of 64 columns and better than our old hand-written evaluation, but cost several times as much as the small net; the curve does not lead to our net.
4. **Cost:** 48 boards (24 questions, two sides) with 288 counts and their weights: +18% time a node on AVX2, +14% on AVX-512. Within 3 to 4% fits one family of 8 boards. The code is not tuned.

## On top of the shipped net

Its own small layers (139,000 weights) trained on over 6 million Lc0 positions, with the counts as further inputs of the first one; the base is the same training without counts. Less error than the base, in %, 95% intervals (T 390,677 held-out positions, J 10,000 quiet positions judged by outside engines, N 31,446 nodes of the search tree):

| arm | T | J, quiet | N |
|---|---|---|---|
| plain counts of reach (`mob`) | -0.02 [-0.05, +0.02] | -0.19 [-0.39, -0.00] | -0.02 [-0.07, +0.05] |
| library by hand, 24 | +0.04 [-0.00, +0.08] | -0.31 [-0.54, -0.11] | +0.15 [+0.07, +0.23] |
| **learned, 24, up to three layers** | **-0.00 [-0.02, +0.02]** | -0.07 [-0.19, +0.04] | -0.01 [-0.04, +0.02] |
| the same, alignment broken | -0.01 [-0.03, +0.00] | -0.01 [-0.09, +0.08] | -0.02 [-0.04, +0.01] |
| learned, 6 families of 8 boards | -0.01 [-0.02, +0.00] | +0.07 [-0.01, +0.16] | +0.00 [-0.02, +0.02] |
| 311 at once (18 million positions, shared weights) | -0.14 [-0.21, -0.07] | -0.27 [-0.80, +0.17] | +0.29 [+0.14, +0.43] |
| the same, alignment broken | -0.31 [-0.38, -0.24] | -0.29 [-0.72, +0.13] | -0.04 [-0.18, +0.08] |
| *planted mask, given outright* | *+0.91 [+0.85, +0.97]* | *+0.73* | |
| *planted, to be found (8 circuits)* | *+0.83 [+0.78, +0.89]* | *+0.71* | |
| *planted, alignment broken* | *+0.12 [+0.09, +0.15]* | *+0.15* | |

- The greedy choice promised 0.56% on the positions it chose from and kept nothing: with so little to find it followed noise. That is why the 311 were offered all at once. What is left is a few hundredths to 0.2%, far under the bar of 1.5%.
- **Depth:** nothing to gain from it where there is nothing to gain. The circuits could say all four of the author's examples (outpost in two moves, protected check, overloaded guard, escape square lost to a pawn move).
- **The letter of the rule:** CLOSED asked for two instruments to agree. The second, small nets, was not valid by its own test (relations brought them 1.8 to 2.5% on T, 3% was asked). In them masks on top of relations did gain (0.35% [0.28, 0.41] after one pass, 5.4 against 2.5% when both learned together). So by the letter MARGINAL; by the instrument that looks at the net we ship, no. I would not spend card time on it.

## In place of the relations (the owner's question)

Our full net before attack inputs (1,536 columns), small layers trained on in the same way; the step is today's net against it.

| arm | T, share of the step of 8.76% | J, share of 18.2% | N, share of 12.3% |
|---|---|---|---|
| plain counts of reach | 0% [0, 0] | 1% [0, 1] | -1% |
| library by hand | 2% [2, 3] | 2% [1, 3] | 4% [4, 5] |
| **24 chosen for this net** | **3% [3, 4]** | **3% [2, 4]** | 5% [5, 6] |
| the same, alignment broken | 0% [0, 0] | 0% [0, 1] | 0% |
| 311 at once, less their broken twins | 4% [3, 5] | 1% [-1, 3] | 5% [4, 6] |

**Does it hide behind the frozen layers below?** Hardly. In the small net the same freezing still shows 6.1% of the 7.4% that masks bring when everything learns, five sixths. Corrected by that, the share is about 4%.
**Cost against relations:** the engine built without relation rows needs about a third less time a node (288 ns on AVX2; rough, since it searches another tree). 48 boards cost 139 ns, about half of that, for a thirtieth of the gain.
**Why.** My reading, not tested: that a square is attacked and by how many is something 1,536 columns work out from the pieces; what relations add is *which* piece on *which* square hits *which* other, and a count by region throws just that away.
Pawn pairs were not tested. They are relations by square too, so I expect the same.

## In tiny nets

128 columns, each arm trained on from the same pieces-only net, 120 million samples; less error than the pieces-only net trained on equally (seed 1; seed 2 below):

| arm | T | J | N |
|---|---|---|---|
| 75,040 relation rows | 2.55 [2.00, 3.06] | 3.6 [0.4, 6.7] | 12.2 [11.2, 13.2] |
| **24 masks** | **7.39 [7.08, 7.69]** | **10.0 [8.3, 11.5]** | 12.7 [12.0, 13.4] |
| the same, alignment broken | 0.77 [0.62, 0.92] | 1.5 [0.7, 2.3] | 0.5 [0.2, 0.7] |
| relations and masks | 5.40 [4.83, 5.90] | 9.5 [6.4, 12.5] | 16.1 [15.1, 17.1] |

**Seed 2** (pieces-only, masks, broken): masks 7.13 [6.86, 7.44] on T, 9.7 [7.8, 11.5] on J, 12.3 [11.7, 12.8] on N; broken 0.72, 1.1 and 0.4. 311 masks gave seed 1 less than the 24 chosen ones (6.3 against 7.3% on the first 283,000 test positions; the rest of its file was lost when I stopped the run too early).
Here alignment carries the gain (7.4 against 0.8%): the idea itself is right. But relations need far more than 120 million samples for their rows, so the order of the two would turn with training; and even with masks such a net has 1.9 times the error of the shipped one (127 against 68 in units of 0.0001).

## A bitboard net by itself (question 2)

Chosen one after the other on top of plain material, with a layer of 32; 3.3 million Lc0 positions, six passes, the same for the piece-square nets beside them. Squared error x 10,000:

| evaluator | T, Lc0 | J | N | time on AVX2 |
|---|---|---|---|---|
| material, by phase | 246.9 | 473 | 1,144 | |
| counts of reach by kind | 209.3 | 340 | 1,095 | |
| our old hand-written evaluation | 200.5 | 343 | 952 | not measured |
| **12 circuits** | 189.6 | 303 | 1,049 | 60 to 80 ns (from the prices above) |
| **24 circuits** | 177.5 | 276 | 976 | about 140 ns |
| **48 circuits** | 168.9 | 257 | 911 | about 260 ns (scaled) |
| **96 circuits** | 159.7 | 238 | 877 | about 500 ns (scaled) |
| piece-square net, 16 columns | 191.2 | 301 | 1,070 | about 20 ns (counted, no code) |
| piece-square net, 64 columns | 180.6 | 268 | 1,045 | about 25 ns (counted) |
| piece-square net, 256 columns | 171.4 | 246 | 1,015 | about 60 ns (counted) |
| full net before attack inputs | 78.5 | 106 | 695 | |
| today's net | 71.8 | 87 | 603 | about half the time a node: 400 to 500 ns on this server |

- **The bar is missed on both counts.** At equal time the piece-square net is ahead (48 circuits at 260 ns reach what 256 columns do at about 60). And each doubling of circuits takes only some 9% off the distance to today's net; at that pace the old net is more than twenty doublings away.
- Circuits are relatively strong at tree nodes (N), where pieces hang: 24 of them beat 256 columns there.
- **Not closed for good:** greedy choice on 3.3 million positions is weak training. Published logic nets show the price of accuracy: [86% on small pictures took 61 million gates](https://arxiv.org/abs/2411.04732), after wirings without a sense of place had [stopped at 62%](https://arxiv.org/abs/2210.08277); [learned wiring](https://arxiv.org/abs/2607.09399) needed about 50 times fewer gates for handwritten digits. We can pay for a few hundred.
- **A proper training** on the card would need soft gates over 64-bit planes with straight-through rounding, about a week of trainer work (my guess), and a run like a 1/10-scale net (about 1.5 hours on a rented 5070 Ti, by the [measured speeds](rented-machines-2026-12-29.md)). Odds that it reaches today's net within its time: I would say 1 in 50. I do not propose it for the processor engine.

## Cost in the engine

A shadow path works out the masks at every evaluation from the attack sets the relation code already holds, and throws the result away; 590,184 bench nodes with and without. Zen 5 server, one core, games running on the others, about 83 interleaved rounds, time a node against the engine without it:

| | AVX2 kernels | AVX-512 |
|---|---|---|
| unions of reach by kind and side only | +1.9% ±2.5 | +4.8% ±2.1 |
| 48 boards, with counts by region | +10.2% ±2.8 | +10.0% ±2.3 |
| **48 boards, with the product of 288 counts and 16 rows** | **+17.6% ±3.1** (139 ns) | **+13.6% ±2.3** (88 ns) |
| the same with a simpler set (chain of 9, not 17) | +12.4% ±2.4 | +14.1% ±2.6 |
| 16 boards | +5.5% ±2.5 | +9.0% ±2.5 |
| 8 boards | +3.9% ±2.4 | +8.7% ±2.1 |

- **The unions are nearly free** once the reach of a side stays in registers (my first version cost three times as much). The masks are cheap too (a rough run found no difference to the unions alone): 122 two-input gates, about 83 three-input ones, on registers of eight boards. **The dear part is counting by region and multiplying**, and it grows with the number of answers, not of gates.
- AVX-512 gains little here: the boards are put together from single words, which a wide load has to wait for. That could be tuned; I did not, as there is nothing to sell.

## What is left of the idea

- Not as a net input, in addition or in place. No training run on the card is proposed for our net.
- **For nets that must be tiny** masks are the best input we have seen at this size. Possible buyers: a first filter before the big net, a policy for the Monte Carlo engine, an evaluator on the graphics card. Those are on the list of `bet-bitboards-1231`.
- **For other studies:** a readout on a frozen net's *output* is blind (it found 0.2% where relations bring 18%); training the net's own small layers on, with the new input, takes two minutes on one core and sees 0.05%.
  And residuals of our own stored labels teach the habits of the older nets that made them (every arm "gained" 0.5% on own games and nothing elsewhere).

## Doubts

- Everything is judged by closeness to deep searches, which has foretold Elo badly. But nothing here came close enough to a gain to ask for games, and by the rule none were played.
- Counting by six regions is one way of pooling. Masks that switch rows on by square would keep the place and would need tables again; that is what relations are.
- The layers below were never trained together with the masks at full size. The small nets say that hides about a sixth; nobody has measured it in the large one.

# Changes of the rules, in order, each before the results it speaks of

**31 December, 20:20 UTC, before any result**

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

**Question 3, from the owner: could masks REPLACE dear inputs (attack relations) instead of adding to them? Rule fixed 1 January, 00:53 UTC, before any result.** Small nets, 128 columns, two seeds. Each seed trains one plain net (`pst`) from nothing, two passes over 20 million positions. All arms go on from it with their new weights at zero, for three passes over 40 million Lc0 positions (120 million samples), same batches: (1) `pst`; (2) `pst` with the 24 combinations chosen on what the *plain* net leaves (`deep`), and with `many` (311 combinations); (3) `rel`; (4) `rel` with `many`; control: `pst` with `brokenmany`.
- *Share* = gain of (2) over (1) as a part of the gain of (3) over (1), on T, bootstrap by 400 records; also on N and J. Cost: time a node on AVX2 in the engine, masks against the whole relation part (the same engine built without relation rows).
- INTERESTING: `deep` recovers at least half (lower end above 0.35), `broken` clearly less, for at most a third of the relations' time. CLOSED: upper end under a quarter, for `many` too. Else MARGINAL.
- It settles nothing unless (3) beats (1) by at least 3% on T. In real nets the step is 8.5% on T and 18% on J, so a small net shows only the quickly learned part of what relations know, and masks learn quicker than rows: a share measured here is more likely too high than too low.

**Question 3 on a real net (1 January, 02:50 UTC, after seed 1 of `pst`, `rel`, `deep`).** In the small nets 24 masks take 7.4% off the plain net's error on T and 10% on J, relations after the same training only 2.5% and 3.6%: as feared, 75,000 rows have not learned yet, and the 3% on T that the rule asks for is not reached. So the same question is put to a full-size net: **the net before attack inputs** (commit 6294d947, 1,536 columns, no relations), its small layers trained on with and without counts, as in `head`, 6 million positions. The step is known: today's net against that one, both trained on in the same way.
Arms: `mob`, `fixed`, the 24 chosen on what the *old* net leaves (`odeep`), `many` with shared weights, and the broken twins of the last two. Share = gain / step, on T and J. INTERESTING: the best of `fixed` and `odeep` recovers half the step on T (lower end above 0.35). CLOSED: the upper ends of all arms, `many` less its broken twin included, under a quarter. Else MARGINAL. Frozen lower layers understate this; I expect less than the real value of the masks, not more.

*Shortened (03:14 UTC).* The small nets cannot show the relations' known gain (1.8 to 2.5% on T, bars 3% and 8% on J), so more seeds of them decide nothing: the second seed of question 1's small nets is left out, and question 3's `brokenmany` is replaced by `broken` of the `deep` set (ten minutes instead of forty). `rel` with `deep` stands in for `rel` with `many`. (03:40 UTC: in seed 2 the two arms with relations are left out as well, 75 minutes that could not change a verdict.)

*How much does freezing hide? (03:18 UTC, before its result.)* On the old full net the masks recovered 3% of the relations' step with everything below the small layers frozen. To know what freezing costs, the small `pst` net gets the same treatment: `pst` and `pst+deep` with frozen rows, three passes, against the 7.4% found with everything learning. If the frozen run finds at least half of it, the old-net result stands as CLOSED; otherwise it is corrected by that factor before the bar is applied.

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
