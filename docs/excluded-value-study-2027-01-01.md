# When the first move fails, does any other move win? (1 January 2027)

Research branch `excluded-value-0101`, never merged as it is. Proposal: `docs/excluded-value-2027-01-01.md`. Hooks in `src/excl.rs`
(switches `Ex*`, all off: bench 134095), tools in `research/excluded-value-0101/`.

# Rules, written before any result (1 January, 14:25 UTC)

## Criticism of the proposal
1. **The 15% rule can hardly fail.** In a null-window tree every second level consists of nodes where all moves must fail. The
   work after the first move of such nodes, nested work counted once, is most of any alpha-beta tree by construction: the topmost such node
   alone covers everything below it. A perfect answer there is not a shortcut inside the search, it IS the result of the search.
   So the 15% is necessary but says little. What decides is how much of it can be had at a tolerable number of mistakes.
2. **The archive replay does not test the parent's forecast.** Its good rows (55 and 49 misses) use a value for every alternative
   move. That is a look at each sibling, exactly what the idea wants to avoid. Nothing there shows that the parent alone knows.
3. **The question is close to one that the engine already asks**: after the first failure "does any other move win" equals "will this node
   fail low", which null move, the static margins, the expected kind of node and the reductions all answer in part. New is only the
   moment (one failure is known) and that one answer acts on all siblings.
4. The blanket version (late moves at expected all-nodes reduced 2 plies more, 10 to 15% fewer nodes) lost 16 Elo at the long control, so a count of nodes
   saved is never evidence of strength. The cost of the rare miss has to be counted beside it.

## Step 1: counting
Self-play games of main from UHO openings at 25,000 nodes a move (and a smaller set at 250,000), the engine as it plays, warm tables. At each null-window node
outside check, not itself a singular verification, whose first move failed: the nodes spent on the rest as an interval of the
node counter, so that any set of parents can be added up with nested work counted once; who beat alpha, if anybody did; what was known.
Three judges of "no other move wins": the engine itself (live); an excluded search at the same alpha and depth by a second engine
with its own tables; the same two plies deeper (this is called **verified**). On a sample every legal move is searched on its own,
unreduced, at both depths. Intervals by bootstrap over games.
- **S** = share of all nodes in the union of the rests of verified hopeless parents of depth 3 and more. **Upper end under 15%: no leap.**
- **F** = the same for a forecast from what the node knows, fitted on half the games and read on the other half, when it loses
  at most 2% of the later moves that beat alpha in the live search at depth 3 and more (5% also shown). **F under 5% of the nodes: only a better predictor than
  today's knowledge could help. F of 15% and more: there is a patch without any net.** Between: a normal patch at best.
- Controls: a random choice of parents and a forecast fitted to shuffled answers must save no more at the same loss than chance; the three judges
  must agree with the single-move searches on the sample (agreement is reported; under 90% on hopeless ones the judge is not good enough).

## Step 2: games with a free answer
Same binary, 25,000 counted nodes a move, UHO openings in pairs, against main. Oracle: the excluded search two plies deeper, free. Depth 3 and more.
Arms: (A) one ply more for the remaining quiets that the late-move rule covers, no checks; (B) skip the rest, return alpha as an upper bound, no correction update;
(C) shuffled: (A) and (B) with the answer of another node of the same depth, kind and margin band.
- **Upper end of (B) under +20: closed as a leap.** (C) must not gain (upper end under +10).
- If (B) passes: answers blurred to the measured accuracy of step 1's forecast and to d' 1 and 2 above it, mistakes where the
  forecast is unsure. **Upper end at the forecast's own accuracy plus d' 1 under +10: no predictor is trained.**
- (B) also takes strength from looking two plies deeper, not only from saving: an arm with the answer at the node's own depth (`ExDeep` 0) separates the two.

# Results

## Step 1, games at 25,000 nodes (40 games, 2,536 searches, 63 million nodes, 1.54 million failed parents of depth 3 and more)
| work after a failed first move, nested once | share of all nodes, 95% by game |
|---|---|
| no other move won in the live search | 53.2% [52.2, 54.3] |
| **verified: none wins 2 plies deeper (S)** | **47.2% [46.3, 48.0]** |
| verified, at depth 3 to 4 / 5 to 6 / 7 to 8 / 9 and more alone, and by kind | results/count25.txt |

The kill rule (upper end under 15%) does not fire, as predicted above; it says little.

- **Another move wins** at 24% of the parents: 47% at expected cut nodes, 16% at expected all-nodes. The live search finds 59% of those.
- **F, what today's knowledge can get: 14.3% of the nodes [13.1, 15.6]** at 2% of the later winners lost, 9.3% at 1%, 24.6% at 5%. Between the two bars. 13.6 of the 14.3 sit at expected all-nodes. The same skips lose 6.9% of the verified winners.
- **The first failure tells almost nothing.** Without its score, its history and its singular evidence the forecast gets 14.0%. How far the first move failed, alone: 1.1%, as much as chance
  (1.9% for a random choice, 2.5% [1.8, 3.4] for shuffled answers). Depth, kind and margin alone: 8.8%. The new part of the proposal, asking again because a failure was observed, is the part that is empty.
- **Even the excluded search itself, free, two plies deeper**, gets only 22.5% at 2% of the live winners: the live search also cuts on moves that the deeper one refutes (3.5% of parents).
- **The other side.** Of the parents where others win, 40% have exactly one winner, 30% two or three, 30% four and more. The live search cuts at 43% of the first kind and 55 to 65% of the others. Where it cuts, the winner is move 2 or 3
  in 63 to 80% of cases and only 5.8% of all nodes [5.5, 6.0] went into losers before it. So the engine does not waste work there, it misses: the
  winner is reduced or pruned and looks bad. The misses grow with depth (35% at depth 3, 69% at depth 8) and sit at expected all-nodes (61%, against 21% at expected cut nodes).
- **Judge.** Where the excluded search +2 says none, single unreduced searches agree in 97.5%; 95.8% at +0. Where it says some they agree in 100%, but they
  then read the same table entries, so that figure proves nothing. The +0 column is not clean either: the second engine keeps what it learned from the +2 searches. In step 2 `ExDeep` 0 is clean.
- The forecast is worth about d' 0.6 on top of a table of depth, kind, margin and table entry (results/prior25.txt).

### The same at 250,000 nodes (20 games, 347 searches, 87 million nodes)
- S is 68.0% [66.1, 70.2]: it grows with the budget, as it must when the tree gets deeper. Parents of depth 9 and more at expected all-nodes cover 31.0% on their own.
- **F is 31.9% [29.0, 34.9]** at 2% of the later winners lost (1%: 22.5%), **over the 15% bar**: by the rule there is a patch without a net. Chance gives 3.5%, shuffled answers 8.9% [5.6, 12.7].
  22.4 of the 31.9 come from depth 9 and more, nearly all at expected all-nodes. Two warnings: a loss at depth 10 counts here like one at depth 3, and these are the very nodes
  (expected all, depth 6 and more) where the blanket reductions of 18 December lost 16 Elo.
- The first failure adds little here too: 30.3% without it. Depth, kind and margin alone reach 29.0%.
- Another move wins at 21.8% of the parents, the live search finds 59% of those, at depth 11 and more only 17%.

## Added before any game result was read (1 January, 15:00 UTC): the real rule beside the free answer
Because F passed its bar at 250,000 nodes, what the node knows is also played as a real rule, whatever arm (B) gives. It uses the small table of depth, kind, margin and table entry
(src/excl_prior.rs, fitted to the 25,000-node games; no second search, costs nothing): `ExAcc` 0. Skip where the chance of another winner is under 4.7% (`ExCutoff` 300) or 1.8% (400), and the softer form,
one ply more where it is under 11.9% (`ExMode` 2, `ExCutoff` 200). Blurred answers: `ExAcc` 60 (as good as the full forecast) and 160 (d' 1 better), skipping at 300.
- A real rule whose lower end is above 0 at 25,000 nodes goes to 100,000 nodes, then to a timed test. Upper end of all three under +5: no patch of this form.
- The table is the best of three settings on the same scale, so the winner has to repeat.

## Settled before any game result was read (1 January, 15:20 UTC)
**The free answer is capped** at depth 16 (`ExMaxDepth` 16, found in review: uncapped, the second engine ran away in a pawn ending). About 130 games of arm (B) and some of (A) without the cap are dropped unread.

**OpenBench, 25,000 nodes, revision b2dcccc3 on both sides:**
- 238, skip on the exact answer (`ExMode` 4, `ExMaxDepth` 16), 1,000 games: **upper end under +20 closes the idea as a leap.**
- 239, the real rule (`ExMode` 4, `ExAcc` 0, `ExCutoff` 300), 2,000 games.
- 240, blurred answer (`ExAcc` 160, `ExCutoff` 300, `ExMaxDepth` 16), 3,000 games: **upper end under +10: no predictor is trained.**
- The other arms wait for these. The step of 2,000 to 3,000 games replaces the numbers in the plan above.

**What the real rule does, counted on 28 fresh games** (20 at 25,000 nodes, 8 at 250,000; results/overlap.txt). The table with a fixed cutoff is much milder than F, whose threshold was set to lose 2%:

| | 25,000 nodes | 250,000 nodes |
|---|---|---|
| nodes skipped | 5.8% | 10.4% |
| later winners of the live search lost | 1.4% | 1.7% |
| of the skipped nodes, also touched by the blanket rule of 18 December from move 8 / from move 4 | 33% / 55% | 46% / 67% |
| skipped at parents that the blanket never touched, alone | 2.1% | 3.0% |

**(b) Difference from the blanket.** At 250,000 nodes half to two thirds of its work is the blanket's. It differs in three ways: it picks parents by margin and table entry instead of all, it
skips instead of reducing, and it also acts on moves 2 to 7. So it is mostly the same place with a better choice. **Forecast lowered: 0 Elo, give or take 6; one chance in ten that the lower end is above 0.**

**(a) What 25,000 nodes say about longer games.** Before mistakes, 5.8% of the nodes are 0.09 doublings, about +9 Elo if a doubling is worth about 100 there (assumed; the limit test had 198 at 5,000 nodes, the project uses 55 for long games); 10.4% are 0.16 doublings,
about +10 at 65 Elo. The share of winners lost is about the same. So more skipping at depth does not make the rule worth more in long games, and a loss at 25,000 is not expected to turn. Rule: **239 with its upper end under 0
closes the real rule at every budget; a point of -5 or better keeps it alive** for 100,000 nodes and more.

**On the spare server:** the real rule at 100,000 nodes, as many games as fit until 18:15 UTC (about 800, so only to within about 16 Elo). It can show a clear loss or a large gain, nothing finer; it is read together with 239.

## Step 2, games (against main, 95% by pair)
| arm | nodes a move | games | pairs 0 / 0.5 / 1 / 1.5 / 2 | Elo |
|---|---|---|---|---|
| 238 skip on the exact answer, 2 plies deeper, free | 25,000 | 1,024 | 0 25 166 276 45 | **+120.3 [108.5, 132.3]** |
| 240 blurred, d' 1.6 over the table, free | 25,000 | 3,002 | 25 283 694 462 37 | **+23.5 [16.5, 30.6]** |
| 239 real rule: the table alone, skip under 4.7% | 25,000 | 2,012 | 53 283 459 201 10 | **-29.1 [-38.2, -20.0]** |
| the same, stopped at 300 games as a clear loss | 100,000 | 300 | 5 59 64 22 0 | **-54.9 [-76.5, -33.2]** |
| softer real rule: one ply more under 11.9% | 25,000 | 4,000 | 51 474 939 490 46 | +0.5 [-5.7, +6.8] |

- The ceiling is far over its bar (+20), the blurred arm over its own (+10). The real rule is closed at every budget by the rule above, and the forecast of 0 was wrong: losing 1.4% of the later winners costs far more than 5.8% of the nodes bring.
- The softer rule is level. Its upper end is over +5, so "no patch" is not proven by the bar; a few Elo are not excluded.
- **Not played**: the shuffled controls, the answer without extra depth (`ExDeep` 0) and the scale match. So how much of the +120 comes from looking two plies deeper instead of from saving is unknown, and there is no measured control that says no.

## How good must a forecast be?
d' is measured over the table of depth, kind, margin and table entry. All but the played points are estimates.
- **At equal nodes, 25,000:** d' 0 gives -29 and d' 1.6 gives +23.5; a straight line between them puts zero at 0.9 and +10 at **1.2**. The line rests on two points and one cutoff.
- **On the clock: about 1.4 to 2.0, if the forecast is free.** 1.4 if 60% of a gain at 25,000 nodes is left (assumed in the survivors study); 2.0 if every forecast loses as much from 25,000 to 100,000 nodes as the table did (26 Elo, give or take 23).
- **Price:** 0.024 questions for each counted node at 25,000, 0.029 at 250,000. At 8.5 Elo for 10% of time (assumed there too) a question that costs one node-time takes 2 to 2.5 Elo, which is bearable.
- **Best known: d' 0.6** from what the node knows (boosted trees, held-out games), **0.9** with the captures test of every move (below). Equal nodes need 1.2, the clock 1.4 to 2.0.

## Is there a cheap one left?
- **The skip guide's tables**: they judge single moves from depth, history, exchange value and attacks. Most of that, in coarser form, is already in the 0.6. Not tested as an input here.
- **The net's ready activations**: in the skip guide study a head on them added nothing to the ranking of moves (92.6% of pairs against 92.3 to 92.5%). It was not tried on this question.
- **The captures test, measured** (24 fresh games, 521,117 parents, results/capfit.txt; quiescence after every other move, with an empty table of its own):

| forecast, held-out games | d' over the table, 95% by game |
|---|---|
| all the node knows (here from fewer games than the 0.6 above) | 0.42 [0.22, 0.55] |
| + the net's value after every other move | 0.60 [0.45, 0.71] |
| **+ the captures test of every other move** | **0.93 [0.83, 1.00]** |
| control: the test's answers shuffled | 0.46 [0.32, 0.56] |

  The best sign so far, and still under the 1.2 of equal nodes even if it were free: about zero Elo by the line above. It is not cheap either: 0.57 net calls and 0.2 quiescence nodes for each
  counted node. Where no move survives the captures, another move still wins at 11% of the parents. Used on single moves, to keep one instead of dropping the rest, the same sign already plays as the survivors rule.

**Verdict: closed as a forecast to be built now.** The prize is real, but nothing cheap comes near the accuracy. This is a judgement from the numbers above, not a bar that was failed: 240 passed its bar.
It opens again if a sign with d' 1.4 or more over the table is found at no more than about one node-time a parent.
