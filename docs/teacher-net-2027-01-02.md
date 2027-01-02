# A teacher net that never plays (2 January 2027)

Owner's question: a net may be slow if it only scores our training positions. Which net would that be, and would the fast net learn more from its scores than from today's labels?

## 1. The free test of the ceiling. Rules, written 11:03 UTC, before any new number

**Positions.** The 11,904 of `rescore-net-1226` with a search of one million nodes by release 1.0 (judge B): 7,936 of our own games (pool8, November seeds, D20xx, held-out val-g19), 3,968 of Lc0 (2024 and the held-out March). One a game.
**Second judge, S:** Stockfish 19, 250,000 nodes, on the same positions. Third witness: the results of the games, on all 83,000 positions of that study, where a candidate has been computed there.
Other engines measure here; nothing of ours is trained on their output.

**Candidates,** each alone and blended with the stored score (weight and both scales fitted on one half, read on the other, 95% intervals):

- net alone: main's, `h1024bl`, the 1/10-scale nets with pawn pairs (`pairs-s2`), with file facts (`pf-s2`), with king zone, mobility and loose pieces (`pieces-s2`), **with all pairs of men (`ap32h-s2`, +12.8)**; main's with `ap32h-s2` averaged; all of them averaged;
- searches of 300, 1,000 and 5,000 nodes with main's net and with `ap32h-s2`;
- **the yardstick: Stockfish 19's static value**, a net about 100 Elo better than ours at equal nodes in our own search. It stands for a teacher better than any we could train. Read with judge B only (judge S shares its net).

**What counts** is not how close a teacher is, but how much closer the *blended label* gets than the blend with main's own net. That one has been tried: `h1024bl`, a full-size net on such labels, -2 [-6, +2] on the clock.

- **A teacher is worth a card** only if its blended label has at least 5 points less squared error (in percent of today's label's) than the blend with main's net, on our own positions, with both judges, intervals clear of 0.
- **If the yardstick itself does not reach 5 points, a net alone is closed as a teacher** for this blend, whatever its design: even a net 100 Elo better would hardly change the labels.
- Anything between: said as such.

**A second reading, no bar.** A student learns only what is systematic in its labels; noise averages out. So: which part of (truth - label) and of (teacher - label) can be foretold from simple facts of the position (material, phase, pawns, kings, main's value), fitted on one half of the positions and read on the other?

**Added 11:21 UTC, after the first numbers for judge B on the list above, before any number of this part. One look, all moves, or a small search?** (The owner's question: does a teacher reopen the net that reasons over moves and replies?) Same positions, same way of reading, main's net everywhere:

- (a) the net once; (b1) over all legal moves, best of them (about 30 evaluations), plain and with quiescence; (b2) over all moves and replies, minimax (about 1,000), plain and with quiescence; alpha-beta of 50, 200, 1,000 (and 300, 5,000) nodes;
- (c) a fitted formula on what (b2) knows (best, second and third move, soft minima over moves, number of good moves) beside (a): the bound for a layer that looks at replies inside the net.
- **No such layer is needed in a teacher if** 30 to 200 evaluations already bring at least two thirds of what 5,000 nodes bring over (a), blended with the label. **It has a reason again if** that takes thousands **and** (c) brings at least two thirds of it from two plies. If it takes thousands and (c) falls short, two plies are not enough for a layer either.

## 2. Result (2 January, 11:27 UTC): no. A net alone will not make our labels better in a way that matters

One half fits, the other is read; percent of the squared error of today's label; minus is better; 95%. Judge S got through 1,803 of the 11,904 positions (the laptop was needed), spread evenly over the sources.

| Blended label, less the blend with main's net | own, judge B (7,923) | own, judge S (1,202) | held-out own, B (1,982) | Lc0, B (3,965) |
|---|---|---|---|---|
| *blend with main's net itself, less today's label* | *-15.2 [-18.1, -12.3]* | *-22.1 [-29.0, -14.4]* | *-4.4 [-9.0, +0.5]* | *-9.4 [-12.0, -6.9]* |
| `h1024bl` | -0.4 [-1.0, 0.0] | -0.3 [-1.8, +1.1] | -0.5 | 0.0 |
| **all pairs of men, `ap32h-s2`** | **+0.6 [-0.5, +1.7]** | +1.0 [-1.9, +4.1] | -0.7 [-2.4, +1.2] | 0.0 [-0.7, +0.7] |
| its control `pf-s2` | +1.4 [+0.3, +2.5] | +1.3 | 0.0 | +0.3 |
| mean of main's and `ap32h-s2` | -0.5 [-1.1, +0.1] | -0.7 [-2.2, +0.9] | -0.9 [-1.7, +0.2] | -0.1 |
| mean of six nets | +0.2 [-0.7, +1.0] | -0.4 | -0.4 | +0.2 |
| **yardstick: Stockfish 19's static value** | **-4.8 [-6.5, -3.1]** | (its own judge) | -2.3 [-4.4, -0.2] | +1.4 [+0.4, +2.3] |
| 300 nodes with main's net | -7.8 [-10.2, -5.2] | -6.8 [-11.7, -1.8] | -6.6 [-10.5, -2.5] | -0.2 |
| 1,000 nodes | -14.9 [-18.0, -11.6] | -11.2 [-18.0, -3.2] | -8.3 [-12.8, -3.1] | -2.2 [-4.2, -0.4] |
| 5,000 nodes | -30.8 [-34.2, -27.4] | -24.9 [-32.6, -16.6] | -15.1 [-21.7, -7.2] | -6.6 [-9.3, -3.8] |

- **By the rule: closed as a teacher for this blend.** The yardstick misses the 5 points, narrowly (the interval reaches 6.5), and no net of ours comes near them. On Lc0's positions, more than half of what we read, even the yardstick makes the label worse than main's net does.
- **300 nodes of our own engine beat a net 100 Elo better.** Searches with `ap32h-s2` are no better than with main's net at equal nodes: main's has had sixteen times its training. So this says nothing against all pairs as inputs, and a full-length net with them was not tested; the yardstick stands for it.
- **Results of games:** on 13,399 held-out own positions and 27,968 of Lc0 no net, the yardstick included, adds anything to the stored score (weights 0.01 to 0.11, change under 0.1%). On the older own data the yardstick adds 0.3% of log loss more than main's net.
- **What a student could learn from a better label is small:** simple facts of the position foretell 2.9% [1.7, 4.0] of the own labels' error and 7.6% [4.8, 10.2] of Lc0's (judge B). Blending with any of our nets changes that by a point or two. Most of the error looks like noise, which many positions average out. Simple facts are not all a net can see, so this is a hint. Judge S has too few positions for this reading.
- The yardstick was first read in Stockfish's printed pawns (-3.6); those are scaled by material, so the internal units were taken afterwards, in its favour.

### What better labels have brought so far

| Change | Error of the label | Elo |
|---|---|---|
| blend with our own net, full size (OB 230) | about -15% on own, -10% on Lc0 | **-2 [-6, +2]** on the clock |
| the same at 1/10, two seeds | the same | +3.8 [-0.4, +8.0] at 100,000 nodes |
| Leela's BT4 values on all Lc0 positions, 57% of the data | **+50 to 60% (worse)** | +0.3 [-5.5, +6.2] |
| 31M Lc0 positions, Lc0's labels against our 5,000 nodes | Lc0's about half | ours -8.1 ±13 |
| 20,000 nodes in place of 5,000 (27 Nov, fine-tunes) | about -33% | not played; loss -0.6%; five times more positions far better |

**Our nets hardly react to the error of the score half, in either direction.** At the kindest reading of the one full-size test (+2 Elo for 15 points) a point is worth 0.13 Elo, so the yardstick's 4.8 points would bring +0.6.

## 3. One look, moves and replies, or a small search

Share of what 5,000 nodes bring over one look, in the blended label:

| | evaluations | own, B | own, S | held-out own, B | Lc0, B |
|---|---|---|---|---|---|
| (a) the net once | 1 | 0 | 0 | 0 | 0 |
| (b1) all moves, plain | 29 | worse | worse | worse | worse |
| all moves with quiescence | 120 | 14% [7, 20] | 11% [-9, 29] | 25% | none |
| alpha-beta, 50 nodes | 50 | 2% (4,564 of 12,000 did not finish one ply; the one look stood in) | -1% | 8% | none |
| alpha-beta, 200 | 200 | 22% [15, 29] | 25% [7, 40] | 40% [14, 68] | none |
| alpha-beta, 1,000 | 1,000 | 48% [39, 57] | 46% [17, 63] | 55% [29, 83] | 33% [1, 63] |
| (b2) all replies, plain | 880 | worse | worse | worse | 15% [-5, 36] |
| all replies with quiescence | **4,300** | 31% [24, 37] | 33% [12, 52] | 42% [16, 66] | 3% |
| **(c) formula on all of (b2)** | 4,300, or a layer | **38% [32, 45]** | 38% [19, 57] | 44% [20, 74] | 3% [-16, 16] |

- **Which of the two: it takes thousands, but a layer that sees two plies does not get there either.** 200 evaluations bring a quarter, not two thirds; the formula brings 38%, not two thirds. By the rule the layer is not reopened.
- It is nearer than any other idea: the formula gains 11.7 points [9.7, 13.6] on own positions, more than twice the yardstick. But 1,000 nodes of plain alpha-beta gain more than all replies with quiescence at 4,300: **where a teacher may be slow, search is the better way to spend it.**
- Without quiescence, looking at moves or replies does harm: a plain value after a capture is wrong too often.
- The formula is 28 numbers fitted on half the sample. A learned layer could use facts about moves that no value shows, so (c) bounds what the *values* hold, not every possible layer.

## 4. What is known to add strength at equal nodes, whatever its price

Full width (1,024 columns) unless said; 4,000 games at 100,000 nodes, one seed, 6.8 billion positions (1/10), against its own control.

| Idea | Elo at equal nodes | Loss at 1,024 / at 256 columns | Overlap |
|---|---|---|---|
| Pawn pairs, wide | **+16.1 [10.2, 21.9]**, two seeds of loss | 0.74, 0.66% / 1.3% | partly in all pairs |
| All pairs of men, on top of narrow pawn pairs and file facts | **+12.8 [7.1, 18.5]** | 0.51% / 2.2% | sees blockers; its classes see lines too |
| Man behind a blocker | **+9.2 [3.4, 15.0]** | 0.34% / – | with pairs (classes "one between") |
| King zone, mobility, loose pieces | +4.5 [-1.3, 10.3] | 0.45% / 2.1% | with relations |
| Relations trained with shared rows and hold-back | not played | – / +0.45% at 100M, **+0.61 [0.37, 0.83] at 400M** | none: free in the engine |
| Dynamic layers, two fixed reads | not played | 0.36% foretold / 0.99% (512: 0.60) | with lanes, leaves |
| Extra lanes of men (128) | not played | – / 1.0 to 1.3% | may be a head start |
| Attacks in leaves | not played | – / screen waiting; finds linked attacks in a plant | same idea as the two reads |
| Relations on 512 in place of 256 columns | +8.9 ±6.1 | 0.2 to 0.7% | |
| Relations on all 1,024 | not tested at full width | – / nothing lost by using a part | |
| 1,536 columns, with relations | +7.6 ±5.9 | 0.2 to 0.7% | relations took three quarters of what width did |
| 2,048 columns | guess +8 more than today | | |
| First small layer 32 | about +2 (without relations) | 0.5% | |
| 32 output heads | never tested; others report +4 | | none |
| Mean of two nets | +14.9 [6.0, 23.9] and +15.3 [6.6, 24.0] at 25,000 nodes | | averages errors of any kind |
| Floating point | last layer under 1, attack rows about 4 | | none |

Small nets flatter inputs three to four times (2.2 to 0.51, 2.1 to 0.45), pawn pairs less (1.3 to 0.7). **All in one net: the sum is about 70, with overlap I guess +35 to +45 at equal nodes.** That is less than half of the yardstick.

## 5. Price

Yes, the card scores in large batches, and searches too: our card engine plays thousands at once. GTX 1080 Ti: 12.4M nodes/s with today's kind of net (measured). RTX 5090: 70 to 120M nodes/s measured with the older net; 90M and $0.45 an hour used here. Scoring speeds of nets are guesses from training speeds. Traffic not included.

| Teacher, a position | speed, 1080 Ti | 1 billion | 5 billion | 20 billion | rented 5090, 1 / 5 / 20 billion |
|---|---|---|---|---|---|
| main's net, once | 2.5M/s (guess) | 0.1 h | 0.6 h | 2.2 h | under $1 in all |
| everything in one net, once | 0.5M/s (guess) | 0.6 h | 2.8 h | 11 h | $0.05 / 0.2 / 0.9 |
| search, 200 nodes | 62,000/s | 4.5 h | 22 h | 90 h | $0.3 / 1.4 / 5.6 |
| search, 1,000 nodes | 12,400/s | 22 h | 112 h | 450 h | $1.4 / 7 / 28 |
| search, 5,000 nodes | 2,500/s | 112 h | 560 h | 2,240 h | $7 / 35 / 140 |

**What the student must gain.** Scoring with a net costs little; the teacher's own full training is the price: about 68 billion positions at a guessed 1.1M/s on a 5090, 17 h or $8, and twice that if no position is scored by a net that has trained on it. The next full net is expected to bring +3.5 Elo for $4.25. At that rate **the student has to gain about +6 to +7 Elo at full size, some 50 points of label error at the kindest slope above.** Only searches of 5,000 nodes and more move labels that far.

## 6. The plan, if it is ever wanted

**A. The net with everything.** 1,024 columns; relations on all of them, with shared rows; wide pawn pairs; all pairs of men without classes, 64 numbers, hold-back; the man behind a blocker; king zone, mobility, loose pieces; first small layer 32; 32 heads; output in floating point. Not wider: a doubling of width brings less than any of the inputs.
*To build in the CUDA trainer* (two to three days of an agent): shared rows for 512 numbers, triples beside pairs, attack rows on all columns, 32 heads. Relations, pairs, facts and hold-back are there.
**B. The searcher.** Nothing to train: today's engine on the card, 1,000 nodes, on the oldest own positions only, whose labels are worst.

Why full width and 6.8 billion positions: at 256 columns gains were three to four times too large, and at 100 million positions some turned around. Why clean positions: a net that trained on a position repeats part of its label; so teachers are judged on months and games kept out, and a rescoring needs two teachers, each scoring what the other learned from.

| Stage | Hours | Bar, fixed now | My odds (guess) |
|---|---|---|---|
| **0. Free ceiling test** | done | 5 points for the yardstick | **missed: it ends here** |
| 1. Teacher A at 1/10 | 10 to 12 of our card, after the building | on 10,000 clean own positions, blended label 5 points better than with main's net, both judges, intervals clear of 0 | 5% |
| 2. Score what one 1/10 student reads, in a copy; two students against the two controls that exist | 4 + 7 | 8,000 games at 100,000 nodes: +6 or more, lower end above 0. Blended labels had +3.8 and ended at -2, so less is no pass | 10% of the rest |
| 3. Teacher at full length, twice; rescoring; full student | about 55 h of a 5090, $25 | SPRT [0, 5] at 60+0.6 against the same net on today's labels | 35% of the rest |

About 25 hours to the first games, 80 to the end. **A whole road that brings +3 or more: about 1 in 500 by these odds, call it under 1%; expected gain about 0.** B: +0 to +1 Elo, 23 h of our card for the billion positions that a 1/10 student reads of pool8, and no match we can pay for would see it: not started either.

**Better uses of the same things:** the strong but slow inputs go into the net that plays as they get cheap, starting with the shared rows, which are free.

**What would reopen it:** (1) any full-size net that gains 4 Elo or more from labels alone; (2) a static net whose blended label passes 5 points on clean own positions; (3) a cut of our positions to a few billion, where noise in labels counts more; (4) searches of 5,000 nodes at a tenth of today's price.

## 7. Doubts

- The step from label error to Elo rests on few tests, the full-size one with a teacher that had seen the positions and made the scores 3 to 6% smaller. It is the weakest link, and it points the same way each time.
- Judge B is our own older engine and may share blind spots with our labels. Judge S agrees in order and size, on few positions.
- On Lc0's positions judge S cannot tell the blends apart (602 positions; some fits there are poor).
- "100 Elo" for the yardstick: +154 over the net of release 1.1 at 25,000 nodes in our search, less the 50 to 60 that today's net gained. The best outside net measured there is somewhat better still and was not at hand.
- Most positions except val-g19 and March 2024 were in the training data of main's net; that flatters main's net and its blend on the own data. On the held-out own set the picture is the same.
- The blend is the only form tried. Replacing the *result* half by a net's forecast was not: on held-out games no net adds to the score's forecast, and less weight on results lost 27 Elo.

Tools and full tables: `research/teacher-net-0102/`. Nothing was trained, nothing rescored, no training or validation file touched.
