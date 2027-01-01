# Bet 1: does learning what happens to each piece teach a net more than learning the score? (31 December 2026)

The first choice of [the note](search-and-next-leap-2026-12-31.md): "paired futures". Research branch, never merged. Code: `research/bet-futures-1231/`.

# Answer (1 January 2027)

**Closed. What happens to the pieces adds nothing to a move choice beyond quiescence, and learning it teaches a net no more than learning present facts, far below the bar.**

### Test 1: 30,403 pairs of moves, 8,722 own games, judged by two outside engines
Share of the lost score of the baseline (1.63 hundredths a pair) that an arm removes, 95% by game:

| arm | removed | bar |
|---|---|---|
| true events | **+0.4% [-2.6, +3.5]** | 20% |
| events of another, like child (control) | -4.0% [-6.5, -1.4] | |
| foretold events | **-4.3% [-7.1, -1.6]** | 5% |
| foretold score and events over foretold score | -4.8% [-7.5, -2.3] | above 0 |
| value of one 10,000-node search after each move | +83.2% [+81.0, +85.3] | |
| values of all four searches of the line | +90.4% [+88.5, +92.4] | |
| the same and the true events, over the four values | **-0.9% [-1.8, -0.1]** | 5% |
| one search of equal cost (40,000) | +96.3% [+94.5, +98.1] | |
| planted pointer | +33.8% [+31.2, +36.3] | 10%: found |

- **Why the events are worth so little: quiescence has them.** Material won in two plies goes with *deep value less static value* (+0.23), not with *deep value less quiescence* (-0.01). What stays wrong after quiescence is not told by which piece falls, loses a guard or comes into line within four plies.
- It is not only the number of features: 18 summed events instead of 120 give +0.6% [-1.9, +3.1], over shuffled ones +1.5% [-1.1, +4.2] (after the fact).
- The note's worry was the opposite, a large headroom that only means "deeper search". The plain values of the same searches show that one: 83 to 96%.
- The events can be foretold: today's net's 1,024 numbers save 20% of the log loss for captures within two plies, 6.5% for lost guards. The bare board with present facts saves more (32% and 17%). Lines to the king (0.5% of pieces) were foretold worse than by their plain rate.

### Test 2: tiny nets, up to 893,000 positions, 57,437 judged children
Less squared error, percent, 95% by game. One doubling of data is worth about 12.6%.

| `events` over | 1/16 | 1/4 | all | all, 4 times as wide |
|---|---|---|---|---|
| score alone | +7.5 [+6.8, +8.2] | +1.3 [+0.5, +2.0] | **-0.1 [-0.6, +0.6]** | +2.7 [+1.9, +3.4] |
| shuffled events | +0.3 [-0.1, +0.7] | -1.2 [-1.7, -0.6] | -0.4 [-0.9, +0.1] | +1.3 [+0.7, +2.0] |
| present facts | +1.2 [+0.7, +1.8] | +1.3 [+0.7, +1.8] | -0.2 [-0.8, +0.3] | **+0.4 [-0.3, +1.0]** |

- Bar: 0.6 doublings, about 7.8%. "Still useful" began at 0.3 doublings, about 4%. At the full size the upper ends are 0.6% (narrow) and, over present facts, 1.0% (wide): under 0.1 doublings. Quiet children say the same (+0.1 [-0.6, +0.8]; wide, over present facts, +0.1 [-0.7, +0.8]).
- **Nearly all of the gain at small sizes is restraint against overfitting:** nonsense events help as much, and it is gone with more data. The wide net alone overfits again (best after 5 of 8 rounds), and there any second task helps.
- The lost score of the nets' own choices did not change in any arm at the full size (+0.5% [-1.0, +2.1]; wide -0.3% [-2.0, +1.4]). The one hint: the difference between the two children, +1.9% [+1.0, +2.8] over score alone and +1.4% over shuffled, narrow net; not repeated in the wide one (+0.5% [-0.6, +1.6]).
- On today's frozen 1,024 numbers: 1/4 +1.3% [+0.7, +1.9], all -0.1% [-0.6, +0.5], quiet children -0.8% [-1.5, -0.1].

### Did the instrument see?
Test 1: yes, clearly. **Test 2: only just.** Doublings of data are seen easily. The first planted world was missed (-1.4% [-2.1, -0.7]). The second, 60 pairs, was found at 1/16 (+2.7% over the plain label, +0.9% [+0.3, +1.4] over shuffled bits), which meets the rule as written, and *lost* at 1/4 and at all (-1.4% and -2.4%).
So even bits that are part of the answer help a narrow net little, and then take its room. That is a finding about second tasks as well as a weakness of this test; I would not rest the verdict on test 2 alone. Test 1 had to pass too, and failed by far.

### Doubts
1. The intervals of test 2 are by game; seeds (three, wide net two) scatter by about 1%, so differences of 1% are not to be trusted either way.
2. Tiny nets from nothing and one million positions are not our trainer and billions. The trend (gain falls as data grow) speaks against it, but is not a proof.
3. Five kinds of events over four plies, chosen by the note. Longer plans (a pawn run, a regrouping) were not labelled; the mistakes study found those among the causes.
4. The weights and the second planted world were changed after the first results of test 2; the first results are in `results/test2.txt`.

### What could be kept
Nothing for the net bundle: the restraint is only worth something where data are short. Worth knowing elsewhere: 10,000 nodes spent separately on each of the two first moves remove 83% of what the static chooser loses on them.
Cost: 8.5 server hours. Next step: none proposed; my odds that a full training with this second task gives 5 Elo or more: 3%.

# Rules, written before any result

**The weakness of the note's test.** True future events come out of a search below the move. If they help a chooser, that may only say that deeper search helps. So every use of the events stands beside the same searches spent as plain numbers, and a second test asks the real question: from the same positions, does a small net learn *more about the score* if it must also learn the events?

## Data: own games only
- Games of our own (main 5624619b, 1,000 nodes a move, 8 or 9 random plies first), none in any pool or validation set. Roots are drawn evenly from the turns with a score within 700 and more than one legal move.
- Move A = best of a fresh 2,000-node search; B = best of a second one without A. Kept if B's score is at most 150 (1.5 pawns of the engine's scale) below A's. How many turns are kept, and what the two moves together miss, is reported.
- **Main set** (up to 4 roots a game): after each move four fresh 10,000-node searches, one a ply, make the line; also one search of 40,000 (equal cost), one of 250,000 (own deep value, for *fitting*), and two outside engines, 100,000 nodes each (for *judging* only).
- **Learning set** (up to 12 roots a game, other games): one 5,000-node search a child; its value is the label, its own line out of the hash table (extended by 1,000-node searches where short) gives the events. So here the events cost nothing.
- Positions of the main set are taken out of the learning set; positions that occur in two games of the main set stay in one part.

**Events**, for each piece of the child by identity, after 2 and after 4 plies: captured; lost a guard; gained a guard; a slider newly in line with the enemy king with at most one piece between; a pawn newly passed. Ten bits a piece, only changes.
**Present facts** (control), also ten bits a piece: attacked, guarded, each twice, attacked by a lesser piece, by a pawn, attacked and not guarded, in line with the king, passed, no square to go.

## Test 1: headroom and what today's net knows
A small chooser values each child from features; it is fitted on differences between the two children against our own deep value and picks one. Five parts by game, always judged on the part not fitted. Form: the mean of a ridge regression and five small nets (32 wide), the same for every arm.

| arm | what the chooser gets |
|---|---|
| `base` | material, check, capture, static exchange (own and the best answer), counts of present facts, the net's value, quiescence |
| `true` | + the true events, summed by side, kind of piece, event and ply |
| `shuffled` | + the events of another child of the same phase and score band |
| `s1`, `s4` | + the first search's value; the values of all four searches and quiescence at the end: **the same knowledge as plain scores** |
| `s4+true`, `s4+shuffled` | what the events add beyond that |
| `long` | + the one 40,000-node search: equal cost |
| `pred` | + events *foretold* from the frozen 1,024 numbers that the head of today's net reads (one hidden layer of 64, learning set) |
| `pscore`, `pscore+pred` | + the score foretold by the same layer from the same numbers; both |
| `pred-shuf` | + what a layer taught shuffled events foretells |
| `planted` | + a pointer to the better move in 30% of the mistakes of `base`, else 0 |

- *Lost score* of a choice = judges' expected score of the better child less that of the chosen one (the better child is named by one judge and measured by the other, both ways). Share removed = gain over `base` / lost score of `base`; 95% intervals by game. Repairs and new mistakes are both given.
- **Bars from the note:** `true` removes at least 20%; `pred` at least 5% with its lower end above 0 and above `shuffled` and `pred-shuf`. **Mine:** events *add* something if `s4+true` beats `s4` by 5% of the lost score of `base`, lower end above 0; `pred` counts for the idea only if `pscore+pred` beats `pscore`, lower end above 0.
- Learnability: held-out log loss of each kind of event against its rate by kind of piece, and against a layer that sees the board and the present facts instead of the net's numbers.
- **`planted` must remove at least 10%**, lower end above 0, else test 1 is inconclusive.

## Test 2: does it teach?
Tiny nets from nothing: 768 piece squares seen from both sides, 128 wide, a small head for the score; the events are read from the same 2 x 128 numbers by one linear layer, thrown away afterwards. The same positions, order and starting weights in every arm:
`score`; `events` = score + events; `shuffled` = score + the events of a like piece (kind, side, phase, score band) elsewhere; `present` = score + present facts. The weight of the second task is chosen for each arm by itself on held-out *score* loss at a quarter of the data (0.03 to 3), one seed.
Three sizes of data: 1/16, 1/4, all. Three seeds. Training stops at the best held-out score loss.
- **Measure:** squared error of the expected score against the outside judges at the main set's children (not in check), by game; beside it our own deep value, the error of the *difference* between the two children, and the lost score of the net's own choice.
- **Unit: doublings of data**, from the `score` arm between 1/4 and all. This must itself be visible (lower end above 0).
- **Bar: `events` is worth at least 0.6 doublings (1.5 times the data) at the full size, with the lower end above 0 against `score`, `shuffled` and `present`, and its gain has not fallen below half of its gain at 1/4.** Under 0.15 doublings, or no better than `present`: closed. Our nets have billions of positions, so a gain that melts away with data is worth nothing to them; that is why the trend is in the bar.
- **Planted:** a world where the label and the judges' value also contain a sum over pieces "attacked and not guarded" (15 hundredths for a queen, less for lesser pieces). A net taught those bits must beat the net taught the score alone, lower end above 0; else test 2 is inconclusive.
- The same arms on a layer of 64 over today's frozen 1,024 numbers, at 1/4 and all: described, decides nothing by itself.

## Verdict
- **Go on** (one experiment in the real trainer proposed): test 2 passes. If in test 1 `true` misses 20%, no go whatever test 2 says.
- **Closed:** both tests worked and test 2 is under its lower mark, or `events` is not above `shuffled`.
- **Between:** noted with the size, nothing built.
- Test 1 alone cannot give a go: a large headroom with `s4+true` no better than `s4` means "deeper search helps", which we know.

Cost: one small server; a pilot of 100 roots sets the numbers (at least 4,000 pairs in the main set); at most 8 hours tonight. The pilot's roots are not used again.

**Set after the pilot (590 pairs from 170 games, 20:25 UTC), before the main set and the learning set:**
- The pilot is too small to say anything about the events (240 features on 470 pairs: every chooser is overfitted, `base` loses more than always playing A), but it shows the noise: about +-25% of the lost score. For the 5% bar the main set must have about **30,000 pairs**, not 4,000.
- Paid for by cheaper values: own deep value 100,000 nodes instead of 250,000, outside engines 40,000 each instead of 100,000. In the pilot the own deep value picked the judges' move almost always (0.05 hundredths lost against 1.7 for always A), so there is room.
- Added, described only: the same arms on top of the two scores that chose the moves (`pick`), which is nearer to use, and `s1+true` against `s1`.
- Learning set: 48,000 games, about a million children.
- The program was checked against python-chess: 62,460 events and facts of 172 children, none wrong. 99% of the cheap lines come whole out of the hash table.

**Three verdicts (the coordinator's rule for all bets, 20:30 UTC; before the main set). The bars above stay; this replaces "Closed" and "Between":**
- **Pass:** as "Go on" above.
- **Closed:** the planted effect was found, the control is quiet, *and* the upper 95% end lies under what would still be useful: in test 2 the gain of `events` over `score` under 0.3 doublings of data at the full size, or its gain over `present` or over `shuffled` under 0.3 doublings (then the events are not what teaches). For test 1 alone: `pscore+pred` over `pscore` under 2% of the lost score.
- **Marginal:** everything else. A real gain below the bar is described as a candidate for the next net bundle. If the interval is what stands in the way, the sample that would settle it is named and, within 14 server hours in two nights, taken.

**Added 1 January 2027, 01:55 UTC, after test 1 and before any result of test 2:**
- Test 1 is negative in a way that matters for test 2: the events are real (material won along the line goes with *deep value less static value*, +0.26) but quiescence has them already (with *deep value less quiescence*: +0.03). The engine reads its net only after quiescence. A tiny net taught events may look better merely because it learns what captures are on, which our nets have done before and lost games by (test 219).
  So test 2 is also read on **quiet children**: today's net's own value within 20 of its quiescence value. **A pass needs the gain on the quiet children too, lower end above 0 against `score`, `shuffled` and `present`.**
- After the fact, for test 1: the chooser pays about 4% for 120 useless extra features (`shuffled`), so the same test with 18 summed events (`headroom.py`).

**Added 1 January, 03:00 UTC, after the first results of test 2, before the runs named here.** `events` loses to `score` at the full size (-2.8%) and is no better than `shuffled`, but the planted bits were not found either (-1.4%), so by my own rule the test is inconclusive. Two faults of the test, both repaired now:
- The weight of the second task was chosen at a quarter of the data, where any second task helps by restraining the net; at the full size it takes room. Now 0.1, 0.3 and 1 are trained at the full size too (three seeds) and each arm takes its best by held-out score loss, which favours the second tasks.
- "Attacked and not guarded" is probably beyond 2 x 128 numbers, so a second task cannot teach it. Second planted world: 60 pairs of pieces on fixed squares, each on 1 to 5% of boards, worth 12 hundredths either way; the bits mark the two pieces. Sizes 1/16, 1/4, all. **The instrument sees if the bits beat both the plain label and shuffled bits, lower end above 0, at one size or more.**
- To answer "the net was too small": the same at 2 x 512, full size, two seeds.
The bar and the three verdicts stay.
