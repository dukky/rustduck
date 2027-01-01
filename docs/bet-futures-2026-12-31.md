# Bet 1: does learning what happens to each piece teach a net more than learning the score? (31 December 2026)

The first choice of [the note](search-and-next-leap-2026-12-31.md): "paired futures". Research branch, never merged. Code: `research/bet-futures-1231/`.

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
