# A second Rustduck deciding where to spend the next nodes (bet 4, 31 December 2026)

Follows `where-search-pays-2026-12-31.md` ("the note"). There the observers were other engines. **First question here: does a disagreement between two of our own engines tell anything that our search does not know already?**
The larger idea, an engine that learns inside the tree where thinking pays, is not decided by this. A "no" at the root closes the second opinion only. Part B measures the prize and the noise inside the tree.

## Answer
**Closed at the root when the observer is paid for: no second Rustduck tells enough beyond stability, score gap and node share.** Only a free observer of full strength shows something (+0.065 [+0.019, +0.111] hundredths of a point, a third of a doubling), and its cost is far higher than that. A third opinion of our own that settles disputes is clearly worse than the same nodes in one search (-0.20 [-0.29, -0.11]).
Inside the tree the pilot found no prize clear of zero and did not exclude one: what one decision does to the final move is almost all chance. **The larger idea, learning in the tree where thinking pays, is not closed by this.**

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

**Second stage of B, fixed 1 January 00:14 UTC, after the first 11,792 decisions were judged** (reproducible part not clear of zero, too few events to say): every decision of the two passes whose arms changed the final move, and 900 of the others at random, are run again with ten fresh seeds, weighted back to all decisions.
Readings 2, 3 and 5 are then taken from the fresh seeds only (choose by five, score by the other five). Reading 5 against the loss of 1.585: if even the plain sum over all decisions of a search, its upper end, is under 10% of that loss, single decisions of this kind are not worth a learner.

# Results (1 January 2027)

## A. At the root: a second opinion of our own does not pay
6,000 positions, 4,626 games. Main plays another move at 500,000 than at 100,000 nodes in 23%; going on is worth 0.410 [0.329, 0.492], one doubling (100,000 to 200,000) 0.214 [0.147, 0.281]. Known signals alone collect 0.299 of the 0.410 with 40% sent deeper, loss left 1.036; the bar of 10% is 0.104.

| observer | differs from main | S, observer free |
|---|---|---|
| `rel512c` 100k | 33% | +0.065 [+0.019, +0.111] |
| `lc0kb64` 100k | 33% | +0.059 [+0.013, +0.105] |
| `rd11` 100k | 33% | +0.038 [0.000, +0.075] |
| `mcts` 12,500 simulations | 40% | +0.031 [-0.003, +0.065] |
| `wide` 25k | 37% | +0.032 [-0.002, +0.065] |
| `rd11`, `lc0kb64`, `own60kb64`, `rel512c`, `hce`, `rd10`, 25k each | 36 to 58% | +0.022, +0.015, +0.011, +0.008, +0.002, -0.013; all include 0 |
| `careful` 25k | 31% | +0.006 [-0.027, +0.040] |
| all own together | | +0.052 [+0.005, +0.098] |
| `noise` 25k (same net) | 31% | +0.012 [-0.013, +0.038] |
| **planted:** Stockfish, Gaia at 25k | 39% | +0.058 [+0.012, +0.104], +0.088 [+0.042, +0.134] |
| shuffled answers, every observer | | -0.006 to +0.009 (all own: -0.030) |

- **No own observer passes.** The best (`rel512c` with 100,000 nodes) has Holm p 0.032, needed 0.025. Its upper end, 0.111, is just above 0.104, so by the letter of the rule the *free* observer is not closed but marginal.
- **Paid for, it is closed.** Same logs, equal total nodes, observer charged (added after the table above was read; the note's step 2 in replay). Observer plus known signals against known signals alone at 200,000, 300,000 and 400,000 nodes a position:
  no own observer is clearly ahead at any budget. At measured prices the best are `rd11` +0.014 [-0.023, +0.050] and +0.020 [-0.005, +0.044]; highest upper end of all, even at the kindest price, 0.066. An observer of 100,000 nodes costs more than it finds (`lc0kb64` -0.079 at 300,000). Gaia, charged twice our node, stays ahead there: +0.062 [+0.014, +0.109].
- So the note's finding is right and does not carry over: 25,000 nodes of an engine with errors of its own say what 100,000 nodes of a sister say. Disagreement with our own variants marks the positions our stability, gap and node share mark already.
- **Root allocation itself has little left:** known signals against main alone at the same nodes, +0.021 [-0.038, +0.080] at 200,000 and +0.023 [-0.031, +0.077] at 300,000.
- Observer on a spare thread (8 threads): not run, since A did not pass. A free observer at main's strength is worth at most the +0.04 to +0.065 above, 10 to 17 Elo at 55 a doubling before the lost helper is charged, and chosen as the best of twelve. To see +0.03 takes about 32,000 positions.

*Fault found and mended:* `careful` first ran without its options (they exist only in builds with the tuning feature) and was main at 25,000 nodes; as such it was one more control (S -0.016). The line above is the repeat.

## C. A third opinion of our own does not settle the dispute: closed
| | positions | switch to the scout | the same, Stockfish and Gaia |
|---|---|---|---|
| main backed | 673 | -2.262 [-2.844, -1.680] | -2.428 [-2.897, -1.960] |
| **scout backed** | 855 | **-0.855 [-1.382, -0.328]** | +1.051 [+0.580, +1.522] |
| three answers | 619 | -1.338 [-1.798, -0.877] | -0.252 [-0.675, +0.171] |

- **The sign does not turn.** When both sisters at 25,000 nodes name the same other move, main's 100,000-node move is still the better one; switches repaired 47 mistakes of five points and made 81. The same holds for all 20 pairs among five own programs.
- At the kindest price (175,000 nodes): against one observer -0.158 [-0.234, -0.082], **against ordinary search of the same cost -0.203 [-0.293, -0.114]**. At measured prices -0.253. Shuffled tie-breaker: worse still (-0.315).
- The planted pair shows that the test sees: direction right, over one observer +0.083 [+0.019, +0.148] (kind price). But **even Stockfish and Gaia do not clearly beat ordinary main of equal cost:** +0.069 [0.000, +0.138] with their nodes at our price, +0.037 [-0.032, +0.106] at twice. That was the comparison the note lacked.
- Two sisters agreeing against main is a good sign that main should think on (+1.071 [+0.791, +1.351] from 500,000 nodes), no reason to play their move.

## B. Inside the tree: the prize was not shown, and is not excluded (marginal)
23,563 decisions in searches of 50,000 nodes (about 10,100 such decisions per search), then 1,325 of them again with ten fresh seeds.

| | result |
|---|---|
| 1. cutting / fully searching one late move changes the final move | 0.66% [0.57, 0.75] / 0.65% [0.56, 0.74]; a neutral touch of the same decision 0.03% (5,891 decisions); the registered floor, ±1 centipawn everywhere, 6.4% |
| 2. reproducible part of the variance of the effect, both passes | cut +0.042 [-0.029, +0.112] of 0.224, full +0.015 [-0.027, +0.056] of 0.175 |
| the same, fresh seeds | cut +0.011 [-0.004, +0.027], full -0.016 [-0.050, +0.019] |
| 3. prize of a perfect choice at one decision | +0.0014 [-0.0012, +0.0040]; fresh seeds +0.0013 [-0.0052, +0.0078]; with luck 0.0175 |
| 4. decisions a learner needs | not determined: the reproducible variance includes zero. At the centre of reading 2 only hundreds, which is a statement about one known rule, not about learning one |
| 5. times decisions per search, against a loss of 1.585 | useless: intervals of ±13 points and more; savings overlap and one decision says nothing about the sum |
| planted | found: 0.015 to 0.726 [0.423, 1.029], put in 0.709 |

- By the letter, "not this way" applies (the arms change less than the disturbance does). That floor was badly chosen, as said before judging, so I do not use it. "Worth a learner" fails: reading 3 is not clear of zero. So: **marginal**.
- **Looked at afterwards** (the 425 decisions with an effect, the others counted as zero): the prize is +0.0015 [+0.0003, +0.0028] a decision. Inside this group 2.5% (cut) and 0.2% (full) of the variance repeats with another future, neither clear of zero. Cut in halves of five seeds, clear effects agree in sign 59 times and disagree 41 times. Almost all of what one decision does to the final move is chance, from the very same state.
- **Which decisions matter can be foretold; which way, hardly.** From depth, distance from the root, move number, reduction, node kind, margin, history and time in the search: AUC 0.84 out of fold, the top tenth holds 49% of the decisions with an effect (one ply from the root 6.7%, from the seventh ply on under 1%; expected cut nodes 3.1%, others 1.3%).
- This fits what is known: perfect reductions are worth +94 with a judge of every decision, and the fitted rule that saved 37.8% of the nodes played worse. A learner taught by final moves would see mostly chance; a label nearer to the decision carries more, but that is the label which misled the fitted rule.
- **What would settle it:** not more single decisions. Change one *kind* of decision throughout a search (say, all in the top tenth of consequence get a ply more and the rest pay for it at equal nodes), which adds the effects up; matches at fixed nodes then see 10 Elo in about 1,500 games. Less reduction near the root at moves 2 to 4 was tried and rejected, so consequence alone is no promise. My odds: 10% for 5 Elo.

## What to keep
1. A sister engine with *equal* nodes marks trouble about as well as Stockfish with a quarter (+0.06). Useless on the clock, possibly useful offline: to choose positions for deeper labels. Not tested.
2. The larger idea, an engine that learns in the tree where thinking pays, stays open. This study closes its root form with our own present engines, and the learner taught by single decisions and final moves is not supported.

## Doubts
1. Fixed nodes, cold searches, one thread, replay; no clock, no games. The 6,000 positions were used before (not with our own observers).
2. The equal-cost replay in A came after the first table; the clean registered outcome there is "marginal for a free observer".
3. Part C rests on 25,000-node sisters against a 100,000-node main. Sisters of equal strength would reverse the sign sooner, at three times the cost.
4. All our nets share training data; a net from another source, as good as today's, was not available. Gaia's result shows what real independence would bring: +0.06, about 15 Elo.

Server: 4.7 hours with the OpenBench worker stopped. From 23:26 to 23:39 it ran beside the pilot, because a safety timer of mine fired; fixed nodes, so no effect here. Two hours were lost to a waiting loop that saw itself. Raw data: `bet-second-opinion-1231-data.tgz` in the laptop's data folder; outputs in `research/bet-second-opinion-1231/results/`.
