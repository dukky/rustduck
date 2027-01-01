# A second Rustduck deciding where to spend the next nodes (bet 4, 31 December 2026)

Follows `where-search-pays-2026-12-31.md` ("the note"). There the observers were other engines. **First question here: does a disagreement between two of our own engines tell anything that our search does not know already?**
The larger idea, an engine that learns inside the tree where thinking pays, is not decided by this. A "no" at the root closes the second opinion only. Part B measures the prize and the noise inside the tree.

# Rules, written before any result (31 December)

Unit: hundredths of a point of expected score, averaged over all positions. Outside engines judge, or stand in as planted observers. Nothing is trained for the engine. Seen before writing: the note, and its script run on the old files.

## A. The observer at the root
**Positions:** the 6,000 of 28 December (3,000 from matches, 3,000 of the held-out Lc0 month), 4,625 games. **Judges:** PlentyChess 8 and Obsidian 16, 1M nodes after the move, mean of both, stored values used where they exist (30 are repeated as a check).

**Main search:** main 8a962e11, one thread, 500,000 nodes, every finished iteration logged. Question at 100,000 nodes: stop, or go on to 500,000? Gain of going on = judged value of the later move less the earlier one.

**What is known without an observer (K):** same move at 25,000 and 50,000, iterations since the last change, number of changes, node share of the best and of the second move, score trend, closeness of the score, pieces, depth,
and the gap to the best other move from a separate search of 30,000 nodes, free of charge. This is more than the clock rule has.

**Observers, 25,000 nodes each, own table and histories** (100,000 for three of them: what an observer of equal strength would say)
| name | what differs |
|---|---|
| `rd11` (also 100k) | release 1.1: net without attack inputs, older search |
| `rd10` | release 1.0: older net and search |
| `rel512c` (also 100k) | 1/10 net, 1,536 columns, with attack inputs, own training start |
| `lc0kb64` (also 100k) | 1/10 net, no attack inputs, other king layout, Lc0 data only |
| `own60kb64` | the same with 60% own data |
| `wide` | 1/10 net with other extra inputs |
| `careful` | main's net, wider margins and smaller reductions |
| `hce` | main's search with the hand-written evaluation |
| `mcts` | our Monte Carlo engine with its own nets, 12,500 simulations (about the time of 100,000 nodes, so favoured) |

Same net, no other opinion: `noise`, main with -1, 0 or +1 centipawn added to every evaluation. **Planted:** Stockfish 19 and Gaia at 25,000 nodes. **Shuffled:** each observer's answers exchanged within phase and score bands.

**Measure S.** A ridge regression foretells the gain, from K, and from K plus the observer (its flag, the flag times stability, gap and node share, difference of the two scores). Ten parts by game, always fitted on the other nine, five divisions averaged.
Each sends the 40% with the highest forecast on to 500,000. S = gain collected with the observer less gain without; the observer costs nothing. 95% by game. Also with all own observers together (the ceiling), at 20% and 60%, and with boosted trees as a check on the ridge.

**Bars**
- *Own disagreement carries information:* S at least +0.05, one-sided p under 0.025 after Holm over the twelve own observers, and S above that of `noise`.
- *Closed:* none passes, and the upper end of the best one and of all together is under 10% of the loss K leaves (step 3 of the note wants 10% less loss *after* paying the observer, so a free one below that cannot reach it).
- Otherwise inconclusive: more positions, if the server hours allow.
- *Controls:* at least one planted observer must have S clear of zero, else the test is blind and the answer is inconclusive; shuffled answers must be within ±0.03 or include 0.

If it passes: the equal-time test, games with one clock and one of 8 threads as observer, as in the note, with its bar (10% less loss, lower end above zero).

## B. Pilot inside the tree (whatever A says)
**Question:** how much judged score hangs on one internal decision, how much of that is chance, and how many samples would a learner need?

- *Decision:* a late quiet move at a null-window node of remaining depth 3 or more where the reduction rule applies. A first search of 50,000 nodes counts them by depth (3-4, 5-6, 7-8, 9 and more). Two of the four classes are taken per position in turn, and in each one decision with equal probability, so its probability is known.
- *Arms, from the identical state* (the search is deterministic up to there): **cut** (the move is dropped), **full** (searched without reduction), **default**. The rest runs to the same 50,000 nodes in all.
- *Chance:* from the decision on, evaluations get the ±1 centipawn disturbance, two seeds. Default against default with the other seed is the floor.
- *Readings.* (1) How often the final move changes, against the floor. (2) Reproducible part of an effect: mean of (arm - default, seed 1) x (arm - default, seed 2). (3) **Prize of a perfect choice at one decision**: choose the arm with seed 1, score it with seed 2, and the reverse
  (what can be known beforehand at most); the best arm within one seed is given as the upper limit, which includes luck. (4) Decisions a learner needs to show a rule that catches a tenth of the reproducible variance: 7.85 x variance of the effect / (0.1 x reproducible variance).
  (5) Prize times decisions per search, set against the loss a 50,000-node search leaves: an upper limit, since savings overlap.
- **Worth a learner from final decisions:** reading 3 clear of zero and reading 4 at most 2 million decisions (about what eight servers make in a week; recomputed from the measured rate). **Not this way:** the arms change the final move no more than the floor + 2 points in every class, or reading 4 over 20 million. Between: noted.
- *Planted:* in 5% of the decisions the `full` effect is replaced by a real one, the same position's move at 200,000 nodes against that at 50,000; reading 2 must rise clear of its old value.
- It is set beside: perfect reductions +94 Elo, none of it captured; the fitted pruning rule that saved 37.8% of the nodes and played worse.

Machine: one small server, at most 14 hours (8 at first).

**Added 20:28 UTC, before any result of the searches was looked at (owner: tests should be fair and not stop an idea for being marginal):** three verdicts. *Pass*: the bar. *Closed*: the upper end is below what would be useful (10% of the loss for A) and the planted effect was found and the control quiet.
*Marginal*: anything between, or a real effect under the bar; it goes on to the next cheap step or names the sample that would settle it. The bars stay.

## C. A third opinion that settles the dispute (added 20:30 UTC, before any answer of an observer was compared with anything)
From `settling-disagreements-2026-12-31.md` (54252d81). Own verdict; A and B are not touched.
- **Pair, fixed now:** main at 100,000 nodes; *scout* `rel512c` at 25,000; *tie-breaker* `lc0kb64` at 25,000, asked only when the scout differs. It backs one of the two: that move is played. It names a third move: main goes on to 500,000. It never sees the proposals.
- **Costs** in main nodes: measured time per node of each program on the server; and, as the kindest case, every node at main's price.
- **1. Direction:** switching to the scout's move is worth less than zero when main is backed and more than zero when the scout is backed, both intervals clear.
- **2. Against one observer at the same total cost:** scout only; the affordable number of disputes goes on to 500,000, those first where main changed its move since 25,000 (ties at random, in expectation).
- **3. Against ordinary search at the same total cost:** main's own move after exactly the mean cost of the rule. **Pass:** at least 10% less loss, lower end above 0. **Closed:** direction fails with intervals that exclude the size seen with outside engines, or the upper end of 3 is below 10% of the loss, at the kindest price. Else marginal.
- Controls: tie-breaker shuffled within phase and score bands; `noise` as scout, tie-breaker or both; main at 25,000 as scout. Reported: repairs and spoiled moves of 5 points or more that both judges see. Planted: Stockfish and Gaia as the pair.
- Other pairs of own programs are exploratory.

**Added to B, 31 December 23:47 UTC, after the first 2,600 decisions' moves were counted (0.3 to 1.3% of them change the final move, the ±1 disturbance changes 4 to 9%), before any was judged:** the disturbance touches thousands of evaluations and is no fair floor for one decision. A third run gives a neutral touch of *one* decision:
its default search done twice (tables and histories are touched, nothing is decided). The registered floor is still reported.

**Second stage of B, fixed 1 January 00:20 UTC, after the first 11,792 decisions were judged** (reproducible part not clear of zero, too few events to say): every decision of the two passes whose arms changed the final move, and 900 of the others at random, are run again with ten fresh seeds, weighted back to all decisions.
Readings 2, 3 and 5 are then taken from the fresh seeds only (choose by five, score by the other five). Reading 5 against the loss of 1.585: if even the plain sum over all decisions of a search, its upper end, is under 10% of that loss, single decisions of this kind are not worth a learner.
