# Deciding within a microsecond: who has solved our shape of problem? (31 December 2026)

Second round of reading, from our four problems outward. Reading, and two small calculations on a laptop; no engine was built, nothing trained or played.
**E** = seen in a source or measured by us, **C** = calculated here, **G** = my guess. 95% ranges.

The four problems: (1) the net cannot say that two facts concern the same piece; (2) a perfect value at two cuts is worth +167 Elo and nothing foretells the errors; (3) the search decides what not to look at; (4) one branch hardly teaches another.

## 1. The answer

1. **Bet a card night on problem 1, in one form more than planned.** Tonight's piece-state test asks whether a small layer for each piece sees more (`r2`), and whether 8 learned states can carry it in an engine (`code8`). By its rule, if the first passes and the second fails, the idea ends.
   **It should not end there.** Particle physics runs the first form itself, a small net for each particle and a sum over them, in under 100 ns. For us I calculate about 110 to 200 ns an evaluation, if only the pieces that a move touches are done again. One more arm, about two card-hours.
2. **No server week.** I found nothing for problems 2, 3 and 4 that earns one.
3. **The idea I liked most failed on my own desk.** Robotics, databases and planning have an answer to "we cannot tell which cheap estimates are wrong": do not predict, check only the estimates that the present answer rests on. In a toy game tree aimed checks clearly beat random checks, and still do no better than searching deeper for the same nodes. Section 4.
4. **Why the other fields help so little with problem 2:** a processor's hard branches come back at the same address, thousands of times. Our errors do not come back: even where the exact position was stored, they explained 1.1%.
5. **What would be a leap:** the second reasoning step inside the net at under 10% of the time. Everything else here is worth three Elo or less, if anything.

| # | Idea | Problem | Time a node | Elo if it works (G) | Odds (G) | First test |
|---|---|---|---|---|---|---|
| 1 | A small layer for each piece, redone only for touched pieces | 1 | +7 to 10% (C) | +15 to +50 on the clock | useful 8%, leap (+40) 3% | one more arm in tonight's test, about 2 card-hours |
| 2 | Histories that learn from the error of their sum | 3, 4 | about 0 | 0 to +5 | 12% | shadow tables, half a day of one server |
| 3 | Check the leaf that the verdict rests on | 2 | 3 to 10% of nodes | 0 to +15 | 4% | toy done: against it. Free leaf checks in games only if a server is idle |
| 4 | A reply that refutes everything refutes this move too | 3, 4 | 2 to 5 ns (G) | 0 to +8 | 4% | a log, two hours |

## 2. Idea 1: a small layer for each piece (Rustduck, problem 1)

**Mechanism.** Every piece keeps a short sum (32 numbers) of its own relations. The sum goes through one small layer *of its own*, and the results are added over the pieces. "Pinned" and "guards the queen" meet inside that layer because they are in the same sum. When a move changes a relation, only the two pieces at its ends are done again: subtract the old output, add the new one.

**Why the present net cannot do it cheaply (C, `join.py`).** Our head multiplies sums over the whole board. Databases know the trick by which such products count matches: give each square a random sign in each column, and only facts of the same square survive (the sketch behind join-size estimates; from memory, not reopened).
It costs columns. To count "attacked pieces that also guard something", with 8 and 10 such facts on the board:

| products spent on this one question | 64 | 128 | 256 | 512 |
|---|---|---|---|---|
| typical error of the count | 1.11 | 0.78 | 0.56 | **0.40** |

We have 512 products a side for *everything*. So one such question, asked well, would take all of them. That fits what we saw: more width stopped paying, while relations gave +80 at equal nodes. It is an argument about one way to do it, not a proof: a trained net may find cleverer shortcuts for common cases.

**Who does this.**
- [JEDI-linear](https://arxiv.org/abs/2508.15468) (CERN trigger): the pairwise net was too dear. They made the pair step linear, so it becomes a sum, and kept the small non-linear layer *for each particle*. 82.4% against 81.2% for the best pairwise net at 50 particles, 93 ns against 905. **The non-linearity by particle is what they kept.** Chips, not a CPU; no incremental update.
- [Rapfi](https://arxiv.org/abs/2503.13178) (Gomoku, alpha-beta, CPU): patterns looked up, summed *at each point*, a non-linear step at each point, then the sums; only touched points are redone. About 400 Elo over the best rival on a CPU. Its largest net was the *weakest* in alpha-beta (−38 to −82): updates got too dear. A warning on size.
- I have not found it in an incrementally updated chess or shogi net. My search was short, and shogi's is mostly in event papers.

**What is different from what we have.** `wide` (hand-made first-order state) added nothing on top of relations. Tonight's `code8` turns the state into one of 8 rows of 1,024 numbers: each flip costs two long rows from a large table. Here nothing is rounded to a code and no long row is touched.

**Design.**
- State of a piece: 32 numbers of 8 bits = a row for its kind, square and own king's block, plus a row for each relation it is part of. Rows by *kind* of relation without the attacker's square (7,680 rows x 32 bytes = 246 KB for each end, fits the second-level cache). The piece's own row carries its square.
- One layer 32 → 32, clipped, summed over own and enemy pieces separately; the two sums go **straight into the 16-wide layer** as 64 extra inputs for each view, not through the 1,024 columns.
- Update: about 6.5 changed relations a view (E), so perhaps 8 touched pieces (G). Refresh when the king changes block, as for the other columns.

**Cost (C, by counting instructions, not timed).** 32 → 32 in 8 bits is about 100 instructions with AVX2, 10 to 12 ns; 8 pieces, two views: 160 to 190 ns, plus 20 to 30 for the rows. AVX-512 about half. Against 1.1 to 2.4 µs a node: **7 to 10%, or 7 to 11 Elo.** Bookkeeping always costs more than planned; allow 15%.

**Test, with its bar.** Arm `small` in `piece-states-1231`: the sizes above, everything else as `r2`, both seeds, side by side with `r1` and `mix` on the same batches.
- **If it can still be added before tonight's run and its review, add it. Otherwise the second card night, and only if `r2` passes its own bar** (10% over `r1` and over `mix`), whatever `code8` does.
- **Go on: at least 7% less squared error than `r1`, lower end 4 or more, and at least 5% less than `mix`.** This is the bar of `code8`; the price is about a third, so it leaves room. Under 5%: closed.
- Then a 1/10-scale net in the real trainer; 4,000 games at 100,000 nodes, bar +25 (15% time costs 15); then the clock.

**Strongest reasons against.** About 90% of the error is common to all our nets; it may be tactics that no static net sees, or the noise of the judges. Search already finds much of what a pinned guard means. And 32 numbers may be too few where tonight's `r2` has 128.

**What makes it a leap rather than three Elo:** it is the only item here that lets the net say something new. The gap to a large net is there (0.049 against 0.072 typical error, E), and other engines' nets are worth 80 to 90 Elo more at equal nodes.

## 3. Idea 2: histories that learn from the error of their sum (problems 3 and 4)

**Mechanism.** We read several counters (main, continuation) and use their sum, but teach each one alone, by a bonus that knows nothing of the others. Processors read their tables the same way and teach them *together*: update only if the sum was wrong or unsure, with a threshold that adapts, a bent transfer curve and a weight for each table ([Jiménez](https://jilp.org/cbp2016/paper/DanielJimenez1.pdf)). Two tables that say the same then share the credit instead of counting it twice.

**What is different.** `tried.py` has nothing on it. Close: reweighting the tables (first-move cut rate stayed within 0.7 points), the bonus curve (+5.9), two-ply continuation (failed three times). A two-ply table that fails when taught by itself is just what joint teaching is meant to repair, which is the one reason to look.

**Rough design.** Error = outcome (cut +1, tried and failed −1) minus a clipped line of the sum; each counter moves by a small share of the error times the depth bonus; no update if right with a margin. Same reads and writes, about 0 ns. The sum also feeds reductions and pruning, so its scale must be matched to today's before anything is played.

**Test, no games.** Shadow tables in a counting build, 600 positions to depth 13; today's rule, the joint rule, the joint rule with a two-ply table; constants chosen on one half, read on the other.
**Bar: first-move cut rate among quiet moves up by 1.0 point, and then, live, at least 3% fewer nodes to depth 13** (noise 2%). Missing either: closed.

**Ceiling.** A *perfect* order of quiets is about 15 Elo, of all moves 35 (E, upper bounds). Expected +0.4. Not a leap by construction.

**The famous finding does not carry over.** Ten branches cause 55% of a processor's misses in a stretch of a program, and eight times the storage gains 2.7% ([Lin and Tarsa](https://arxiv.org/abs/1906.08170)); the cure is a special predictor for those few addresses ([Bullseye](https://arxiv.org/abs/2506.06773)). We have the same concentration (10% of the net's answers hold 95% of the damage) without the address: the places are new positions each time.
Their second finding fits us better: long exact histories *dilute* the signal, because the same cause appears at shifting places. So longer move sequences as keys are the wrong direction for us too.

## 4. Idea 3: check only what the answer rests on (problem 2)

**The thought.** Where checks are dear and errors cannot be foretold, three fields stopped predicting:
- **Robotics.** Find the best path with cheap guesses, check only *its* edges, repeat. 48 to 75 dear checks in place of 949 on arm movements ([Dellin and Srinivasa](https://arxiv.org/abs/1603.03490)); with known answers no method needs fewer ([Haghtalab and others](https://arxiv.org/abs/1710.04101)).
- **Databases.** Take the optimiser's chosen plan, measure its row counts by sampling, plan again, until the plan stays ([Wu and others](https://arxiv.org/abs/1601.05748)).
- **Planning.** Refine a coarse model only where its solution fails ([Seipp and Helmert](https://jair.org/index.php/jair/article/view/11217), summary only).

For us: every null-window verdict hands up the value of *one* leaf. Remember which one. Before a verdict over a large subtree is believed, search that leaf with 100 nodes; if the verdict falls, search the node again, cheaply, from the hash table. No forecast of the error is needed, only the leaf's name. `tried.py` finds nothing like it.
It is not conspiracy numbers (a forecast) and not the picked fifth of 29 December (chosen by kind).

**The toy (C; rules written first, `research/outside-instant-1231/`).** Random trees, 8 moves a node, 11 plies, static value = the sum so far. 2,500 trees a row. Loss of the chosen move against the plain search *at the same number of nodes*; above zero is worse:

| static value | check depth, from plies left | checks of the deciding leaf | the same number of random leaves |
|---|---|---|---|
| no term for the mover | 2, 2 | +0.006 [−0.002, +0.014] | +0.024 [+0.015, +0.032] |
| | 2, 3 | +0.010 [+0.001, +0.019] | +0.013 [+0.008, +0.017] |
| | 1, 2 | +0.033 [+0.025, +0.041] | +0.018 [+0.012, +0.023] |
| with it (second look) | 2, 2 | +0.006 [−0.001, +0.014] | +0.024 [+0.016, +0.033] |
| | 2, 3 | +0.008 [−0.000, +0.016] | +0.011 [+0.006, +0.015] |
| | 1, 2 | +0.010 [+0.005, +0.017] | +0.012 [+0.006, +0.019] |
| | 1, 3 | +0.014 [+0.007, +0.021] | +0.004 [+0.001, +0.006] |

- One more ply of plain search takes off 0.019 to 0.020. **No form of checking beats it at equal nodes.** Even with the leaf searches free the best form gains 0.005, a quarter of a ply.
- Aiming works: with 2-ply checks the deciding leaf beats random ones by 0.012 to 0.018, clear of zero, at similar or higher cost.
- By the reading fixed beforehand this speaks against the idea.

**Why it fails, and the database people knew.** They call it *fleeing from knowledge to ignorance* ([Leis and others](https://www.cidrdb.org/cidr2017/papers/p9-leis-cidr17.pdf)): once the chosen plan is corrected, the optimiser runs to one that merely *looks* good because nobody has checked it. [Perron and others](https://arxiv.org/abs/1902.08291) corrected estimates one by one and some queries became several times *slower* on the way.
The robots escape because their cheap guess is never too pessimistic about a path; ours errs both ways. And a minimax verdict rests on every branch of the losing side, not on one path.

**What is left.** The toy charges the second search of a node in full, where our hash table makes it cheap, and its errors are independent. So it is not proof. If a server is idle for an evening: `src/aid.rs` on `value-ceiling-1230` already swaps in free 100-node values. Arms at 5,000 nodes, 1,000 games each: deciding leaf of every verdict with 5 or more plies left; as many random stand-pat and reverse-futility leaves of the same subtrees.
**Bar: at least +40 free and 30 above random, and still +15 after charging the helper nodes at 76 Elo a doubling.** I expect it to fail, and would not queue it before anything else.

**Read +167 with care.** Those helpers were free and saw 100 nodes deeper at tens of percent of all nodes. Paid for, they would be a many times slower engine. The honest size of problem 2 is the arm `net`: +60 for a real net's worth of improvement. That is problem 1 again.

## 5. Idea 4: one reply refutes them all (problems 3 and 4)

**Mechanism.** Go solvers keep, for each result, the zone it depends on; moves outside the zone need no search ([Shih and others](https://arxiv.org/abs/2112.02563): 68 of 106 problems with it and a matching net, 6 with the net alone). Kaissa's "method of analogies" had a chess form (summaries only; the chapter was not available).
An exact zone does not exist for us, since our value reads the whole board (`outside-compute-1231`). The soft form: at an all-node, two quiet moves were refuted by the same capture. A third quiet move that does not move, guard or shield its victim, gives no check and attacks nothing larger is reduced one ply more.

**Close to it.** Sibling and refutation hints reached 0.001 to 1.6% of nodes; more reduction after a run of instant refutations +0.7 ±5.8; skipping late quiets by their learned effect on the value lost 35 and 60. The new part is only the test "does this move answer the threat". Killers and the hash move already make each such refutation cheap.

**Test.** Log the condition and the full-depth result on 600 positions. **Bar: at least 5% of nodes lie below such moves, and under 0.2% of them would have raised alpha.** I expect the reach to fail.

## 6. Looked good and is not

| Idea | What the source says (E) | Why not here |
|---|---|---|
| **A net made for each root position** (8 expert nets blended by a large net once a move) | [Nene Shogi](https://www.apply.computer-shogi.org/wcsc36/appeal/NENE_Shogi/wcsc36_appeal_neneshogi_20260429.pdf), April 2026, trained on pairs "root, position up to 50 plies later": loss 4 to 5% lower in the middle game, but best-move agreement **63.3 against 64.4%** and no gain in games | Our perfect "briefing" had 2.1% to give. Closed twice now, and one more case of loss not meaning strength |
| Large net at the root, small one at the nodes | [Gupta and others](https://arxiv.org/abs/2006.15212): up to 26% less solving time for integer programs | There all nodes share one constraint matrix and a decision costs milliseconds. Our positions drift from the root, and tables learn within the move |
| Lookup-table nets, logic nets | 10 ns on programmable chips ([PolyLUT](https://arxiv.org/abs/2309.02334), beginning only) | There a table is free wiring; on a CPU every lookup is a load. Our rows *are* the good case of this idea |
| Codebooks of patterns made by a deep net | Rapfi, above | Works because Gomoku lines are few (397,488). Our tables of pawns, kings and material explained 0.6% |
| Global context sent back to every piece | JEDI-linear | Changes with every move, so all pieces would be redone. Only slow context (king block) can stay |
| Shared context for many candidates | [Outbrain](https://arxiv.org/abs/2407.10115): 300 million ad predictions a second on CPUs, with the request's part cached | That is our accumulator. Guessing a child's value from the parent is built and closed (`lazy-eval`) |
| Risk interval in video encoders | [Tissier and others](https://arxiv.org/abs/2103.05319): 47% less time for 0.79% more bits; others compute both choices when unsure | Good only if confidence can be known. That is what we lack. Their loss is also bounded by one block; ours runs up the tree |
| Carry an error estimate up the tree | [Wilson and others](https://www.cs.umd.edu/~nau/papers/wilson2009error.pdf): better than minimax on artificial games | Needs every node's error rate and has no alpha-beta. Our "scores as a spread" is closed |
| Trading models | nothing found with numbers and a method | Not covered |

## 7. Everything read

**F** = main text to its conclusion, without references and appendices. **P** = the parts on our question. **S** = search summary only.

| Source | Read | What is wrong with it for us |
|---|---|---|
| Nene Shogi 2026 (Japanese) | F | One developer, no games table |
| Dellin, Srinivasa 2016 | F, last page of the discussion skipped | Guesses never too high; one path, no opponent |
| Haghtalab and others 2017 | F | Same; worst-case theory |
| Perron and others 2019 | F | 113 queries, simulated |
| Lin, Tarsa 2019 | F | Addresses recur; ours do not |
| Jiménez 2016 | F | Hardware sizes, one bit to predict |
| Rapfi 2025 | F | Few local patterns; its Elo is from games on the clock against slower nets |
| JEDI-linear 2025 | F | Five-class physics data; chips |
| Gupta and others 2020 | F | Milliseconds a decision |
| Outbrain 2024 | F | Mostly engineering of updates |
| Shih and others 2021, relevance zones | F | Exact goals in a corner of the board |
| Wilson and others 2009 | F | Two or three moves a node |
| Wu and others 2016 | P: algorithm, convergence | Finds a better plan near the first one, not the best |
| Leis and others 2017 | P, by search in the text | – |
| Bullseye 2025; Tissier and others 2021 | P: design; related work | – |
| PolyLUT 2023; Generalized Lazy Search 2019 | S and first page | – |
| Seipp, Helmert 2018; bounds and resampling in noisy optimisation; pathology (Nau); method of analogies; relevance-zone tables 2025 | S | – |

**Not covered well:** shogi beyond one event paper and searches (the workshop volumes did not come up), Othello, checkers, xiangqi and bridge (our notes of 16 December and `outside-compute-1231` have them), SAT and planning beyond the refinement idea, trading.

## 8. Where I am unsure

- Whether the nanoseconds of idea 1 hold. They come from counting instructions; our relation code first came out at 2.4 to 2.6 times the node time and was then brought to 1.5.
- The number of touched pieces (8 a view) is a guess from 6.5 changed relations. Tonight's run counts code flips; it could print touched pieces beside them at no cost.
- The toy tree has independent errors, no hash table and no pruning. It can show that a mechanism is weak, not that it is worthless in an engine.
- The second look at the toy came after the first. It repaired a fault of the toy and changed no verdict.
- Odds and Elo ranges are judgement.
