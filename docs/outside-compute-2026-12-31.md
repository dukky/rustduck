# Computer science outside chess: the same decisions for less time (31 December 2026)

Reading, and calculations on the shipped net's own files on a laptop. No builds, games or training.
**Shown** = a source or our own record measured it. **Calculated** = worked out here (method at the end). **Guess** = my judgement. Intervals are 95%.

## The answer

1. **I found no speed idea outside chess that is likely to give Rustduck more than a few Elo.** Most of what the fields offer is in the engine already under another name, or was tried and closed.
2. **One idea deserves a test now, and it is for the Monte Carlo engine:** let the last layer of its policy net learn during the search, from the nodes that search has already settled. It is also my one big bet. Half a day kills it or not, without a game.
3. **One dropped item in Rustduck should be settled, not hoped for:** attack relations without the attacker's square (`kinds512`). The plan of 26 December called it "ready" and "the obvious cheaper form" if relations paid. They did, and I found no record of a run.
   The calculation below lowers my hopes: the shipped net uses the attacker's square a good deal.
4. **What not to do** is worth as much here: 4-bit rows, shared rows, king-free columns, hash table replacement rules, table-lookup products, speculative evaluation. Reasons and numbers below.

| # | Idea | Engine | Expected Elo (guess) | Odds of a merged gain (guess) | First cost |
|---|---|---|---|---|---|
| 1 | Policy that learns inside the search | Monte Carlo | +3 on average; if it works +10 to +40 | 12% (leap of 50 or more: 3%) | about 150 lines, half a day of one server, no games |
| 2 | Relations without the attacker's square | Rustduck | +0.5 on average; if it works +3 to +6 | 10% | 2 server-hours of timing; only then 4 card-hours and 4,000 games |
| – | Everything else | both | under +1 each | under 5% | none: do not start |

## What a gain can be worth

1% of time is 1.1 Elo (76 a doubling). Shares of Rustduck's time and the most each could give:

| Part | Share | At the very best |
|---|---|---|
| Relations, all | 33 to 39% | 18 of it (at most) is fixed for each evaluation, 14 to 22 goes with changed rows (`cheap-net-2026-12-30`, section 5) |
| of it, waiting for rows from outside the nearest caches | 11% on Broadwell, 7% on Zen 5, 4% on an M3 | 4 to 12 Elo if it vanished |
| Hash table entries lost too early | 0.1% of entries at 256 MB | nothing |
| Net values worked out twice | 0.6% at 100,000 nodes | nothing |
| Everything that is not the net | thin: no part has a believable ceiling above 5% (22 December) | – |

## Idea 1. A policy that learns inside the search (Monte Carlo engine)

**Mechanism.** When a node has had enough visits, the search knows better than the net which reply was right there. Take one training step on the *last layer only*, towards the visit shares: `row[move] += rate * (share - prior) * h`, with `h` the net's 256 outputs at that node.
Nodes opened later, elsewhere in the tree, get their priors from the changed rows. The rows go back to the trained ones, wholly or by decay, at the next move.

**Where it comes from.**
- Language models: adapting to the text just read, by gradient steps, took perplexity from 66.1 to 44.3 on WikiText-2 and from 57.7 to 51.1 on Penn Treebank; storing past states with their answers took it from 99.3 to 68.9 (another base model). The gain of the store was 30% there and 16% on a larger training set ([Krause and others](https://arxiv.org/abs/1709.07432), [Grave and others](https://arxiv.org/abs/1612.04426)).
- Games: [Policy Gradient Search](https://arxiv.org/abs/1904.03646) adapts only the policy's head during a search in Hex. About 65 Elo over a fixed simulation policy, about 20 *below* an ordinary tree search. It keeps no tree; it was not tried on top of one.
- Single-player search: [nested rollout policy adaptation](https://www.ijcai.org/Proceedings/11/Papers/115.pdf) helps "when actions with the same code have similar value across a range of nodes".
- Solvers for logic: a conflict found in one branch is stored and cuts others. This is the softened form of that: a tendency and not a proof.

So the parts are old. I have not found the combination, a last layer adapted from the tree's own visit counts *inside* a PUCT search with a trained prior, in chess or Go; my search was short.

**Why it could transfer.**
- It attacks the stated weak side: of the moves that lost games, the opponent's reply had hardly any prior in most of the policy cases.
- The nodes of one tree differ by a few moves. In our own memory study the net's errors correlate 0.50 between positions of a game about one piece apart, 0.28 at two, 0.13 at three. That was the *value* net; nobody has measured the policy.
- A standing bonus on checks gave +38. Rustduck has this ability all along: its history tables carry what one branch learned to the others. The tree search has nothing of the kind.
- Cheap: the changed rows are the ones read anyway, so a prediction costs nothing more. A step costs about one run of the head. Of nodes with a policy 15% reach 9 visits and 7% reach 17; at 32 visits or more the learning should be under 1 to 2% of the time (guess).

**Why it may not.**
- **In-game learning in Rustduck lost 10.4 [3.7, 17.2]** (`net-online-ob-1224`). That was the value net; a shifted value hurts everywhere, a shifted prior only spends visits. It is still the best evidence against.
- The visits follow the prior, so the teacher is biased towards what the net already thought.
- For playouts in Go, remembering the *win rate* of every reply was worse than remembering nothing; only the last good reply helped ([Baier and Drake](https://ke-tud.github.io/lehre/arbeiten/master/2010/Baier_Hendrik.pdf), summary read). Averages over the wrong contexts do harm.
- Better prediction need not mean better play: [a study of retrieval](https://arxiv.org/abs/2408.11815) finds lower perplexity and *worse* reasoning.

**What we have that is close.** `RESEARCH-2026-12-30.md` there sets RAVE and progressive history aside as "built for weak or no priors", without a test. This differs: it learns only the *difference* from the prior, and through `h` it depends on the position.
Its idea 2 (subtree value bias correction, agreed for after the joint tune) is the same thought for the *value*. The two do not depend on each other. The 11th question's probe raised priors, by another search and not by learning.

**Killing test, no games.** 500 roots from whole games and 60 from the lost-game set, 16,000 and 60,000 simulations. Log every node with a policy in order of creation: `h`, legal moves, prior; and, when it reaches 32 visits, its visit shares. Replay offline: the prior of each node as it would have been, using only what was known when it was created.
- **Truth:** a fresh search of 5,000 simulations from 3,000 sampled later nodes, with unchanged priors and an empty tree. Not the shares in the same tree. Leave out nodes whose position the learning has seen.
- **Controls:** (a) steps taken from *another* root's tree: must give nothing; (b) one standing correction fitted over all trees, applied to all: what it gains is a better policy net, not learning in the search.
- Choose the rate, the visits and the decay on one half of the roots, score once on the other half.
- **Bar, against control (b):** policy loss lower by **0.030** or more, interval above 0.015 (about 20 Elo by that project's rough rate, 0.01 = 7 Elo): build it, then 1,000 games at 16,000 simulations, +15 to go on, then the clock. **Under 0.015: closed.** Between: closed too, unless the lost-game replies alone gain a third or more in prior.

## Idea 2. Relations without the attacker's square (Rustduck)

**Mechanism.** A relation row today says "their rook on d8 attacks our knight on d4": 75,040 rows of 512 bytes, 38 MB. `--rel kinds` in our trainer drops "on d8": a tenth of the rows, 3.8 MB. Fewer waits for memory, and an attacker that moves but still attacks the same man changes nothing.
Recommender systems shrink their tables the same way: [parts combined](https://arxiv.org/abs/1909.02107) at a quarter of the size stay within 0.3 to 0.7% of the full table's loss, and [narrower rows for rare items](https://arxiv.org/abs/1909.11810) held accuracy with 16 times fewer weights.
Those tables have tens of millions of rows, most of them hardly ever seen. Ours do not.

**Our own evidence is split.**
- For: in nets 256 wide on 50 million positions `kinds` did as well as the full set (6.1% against 5.6 to 5.9%, one seed). Too few positions for the large table, as its author said.
- Against, **calculated on the shipped net**, frozen, on 20,000 positions of `val-g19`:

| Change to the shipped rows, no retraining | Loss | Changed rows after one move |
|---|---|---|
| as shipped | 0.01864 | 6.3 a side |
| no attacker's square (each row the mean of its kind) | **+13.7 ±1.6%** | 5.5 |
| no victim's square | +13.9 ±1.5% | |
| sum of one row without the attacker's square and one without the victim's | +7.1 ±1.1% | twice as many |
| victim's square and direction of the attack (33,600 rows) | +1.1 ±0.6% | 5.8 |
| the same, next to the victim or further away (47,040 rows) | +0.3 ±0.4% | 6.1 |
| no relations at all | +103 ±5% | |

Retraining wins much of this back, how much nobody knows. But the square is not noise: 39% of the rows' weighted size lies in it. Even the 61,000 rarest rows, 5% of all uses, carry it: putting the kind's mean in their place costs +2.4 ±0.3% (120,000 positions).
The direction forms are nearly free but save almost nothing: 3 to 7% fewer changes, and half the table at best.

**Arithmetic.** Relations gave about 80 Elo at equal nodes for 3.2% of loss, so 1% is about 25 Elo here. At best `kinds` saves 6 to 10% of time (guess: most of the waiting, an eighth of the changed rows). It pays only if it loses less than about 0.3% of loss after full training.

**Killing test, in this order.**
1. **Time, no training.** The zero-row net of `cheap-split-1230` with row numbers folded into 7,680 rows: same tree. Two hours on an AVX2 and an AVX-512 server. **Bar: 6% on AVX2 and 3% on AVX-512**, else closed.
2. One 1/10-scale arm against its control, about 4 card-hours; the switch is in the trainer, the engine and card code for its numbering are not checked. 4,000 games at 100,000 nodes: **below −6 closed**.
3. 4,000 games at 10+0.1: **+6 or more**, then 60+0.6. Remember that a 1/10 arm flatters small tables: a full run teaches the rare rows ten times better.

Rank it behind the arms already waiting (through-blocker, 768 columns).

## One big bet

**Idea 1 is the bet.** *The new ability:* today the Monte Carlo engine's net knows at the millionth simulation what it knew at the first. With this it would learn, during the game, which reply answers which threat *in this position*, and use it in branches it has not opened.
Not a better choice among signals at hand, which some twenty closed ideas were: it changes what the net itself says. It also avoids their common failure, forecasting the *size* of an error: it learns the direction of an error already seen.
*Why perhaps nobody has done it here:* GPU engines work in large batches with weights fixed on the card, and changing them in mid-search is awkward. On a CPU with a small last layer it is a few additions. That is a guess about reasons.
*Ceiling:* the test above, half a day. A leap needs about 0.07 of policy loss; I give that 3%.

**For Rustduck: none.** The boldest candidate was *reusing reasons*: [partition search](https://arxiv.org/abs/1106.0669) in bridge stores a result for the whole set of positions to which its reason applies, and cut the effective branching factor from b to b^0.76. Clause learning does the same in logic. It would be new knowledge for the table, so I looked hard. It dies on paper:
- A reason must name the few facts that a result rests on. Our value reads every piece and every attack; any quiet move changes it. No fact can be left out safely.
- 55% of our nodes end in a static cut. There the "reason" is the net's whole value, and there is no refutation to reuse.
- The soft form, judging by similar positions, is closed: 1.1% of the error.

## What looked good and is not

| Idea | Why not |
|---|---|
| **4-bit relation rows** ([4 bits are best per bit](https://arxiv.org/abs/2212.09720) for language models) | Calculated: +0.5 ±0.3% loss with a scale for each 64 values, +0.8 ±0.4% with one a row, +0.9 to +8% with one fixed step. Halving the rows saves at most half the waiting (5.5, 3.5 and 2%), before unpacking. The loss is about 12 Elo at the rate above, less after training with it; the gain at most 4 |
| **Leave out the weakest rows** | Calculated: the weakest 5% of uses cost +0.1 ±0.2% loss, 10% +0.6 ±0.4%, 20% +2.6 ±0.7%. 5% fewer changes is about 1% of time, and `--rel-lean` showed that choosing eats half |
| **Group often-used rows together** | Use is very uneven (calculated: 437 of 75,040 rows make 50% of uses, 3,400 make 80%, 7,700 make 90%). But each row fills whole cache lines, so the caches already sort them; the waits come from the rare tail |
| **One stored copy for the 13,062 equal pairs** | The second read would be free: 10.3% of changed rows, so at most 1.1% of time on Broadwell and 0.7% on Zen 5. Working out which copy to use costs part of that. Reading once and adding twice was 3 to 4% slower. At most a line in some later speed round |
| **Shrink rare rows, or lean them on their kind's mean** | Calculated on 120,000 positions: −0.07 ±0.06% at best. The rare rows are not undertrained; no gain for the trainer here |
| **King-free columns**, so that a king move refreshes only part (a "view" independent of the changing key) | Refreshes were 10 to 14% of time before relations, less now, so at most about 5% is saved. Calculated, frozen: one row for all king blocks in the relation columns alone +33%, in the others +17%. Retraining repairs part; my odds are 5% |
| **Order matters: views of views** ([DBToaster](https://infoscience.epfl.ch/record/178331/files/pvldb2012-dbtoaster.pdf?version=1), [heavy and light keys](https://arxiv.org/abs/1907.01988)) | We have the first level (sums from the nearest evaluated position, one stored sum per king block). The next level, sums of rows that change together, needs a table far larger than the cache |
| **Hash table: cost-aware replacement, admission** ([TinyLFU](https://arxiv.org/abs/1512.00727), [insertion policies](https://www.doi.org/10.1145/1250662.1250709)) | They help when the working set exceeds the cache. We lose 0.1% of entries too early at 256 MB. At 16 MB it is 2 to 4%, but nobody rates us there. Admission by depth was tried and lost at fixed nodes (`research/tt-admission`) |
| **Speculative decoding** ([Leviathan and others](https://arxiv.org/abs/2211.17192)) | It trades more arithmetic for less waiting in line, and is "not helpful" without spare compute. Our form is guess the value, skip the net: closed at −10.5 ±10.6, and the predictor alone costs 2% |
| **Early exit, cascades** | Lazy evaluation, deciding without relations (9% of evaluations, 3% of them wrong) and question 60 (−13, −22) are this idea. Closed |
| **Products by table lookup** ([Maddness](https://arxiv.org/abs/2106.10860), [LUT-NN](https://arxiv.org/abs/2302.03213)) for the Monte Carlo engine's policy layer (20% of its time) | Made for many inputs against one matrix; ours come one at a time and are sparse. Used directly inside a whole net it cost 80% accuracy on CIFAR-10; trained for it, 1 to 2.4 points on larger tasks. Weaker priors have cost us 13 Elo for less |
| **Send only what changed between layers** ([delta networks](https://arxiv.org/abs/1612.05571)) | Pays when few units change. One move touches all columns; reusing the parent's sums after the first layer was tried and closed |
| **Sparser activations** ([ReLU strikes back](https://arxiv.org/abs/2310.04564)) | We skip zeros already. Training for more zeros lost 6.1 [1.4, 10.8] in timed games |
| **Hide memory waits by interleaving** ([coroutines](https://arxiv.org/abs/2010.15981): close to twice as fast in read-heavy databases) | Needs independent lookups to interleave. Two descents at once were 10 to 12% slower in the Monte Carlo engine; working out another accumulator while waiting gave +1.0 ±1.1% time in Rustduck |
| **Better code layout** ([BOLT](https://arxiv.org/abs/1807.06735): up to 8% on data-centre programs) | Those are huge programs. On ours, on top of a profiled build: +0.1 ±1.3% and −1.9 ±1.7% time. Context-sensitive profiles: 1 to 5% reported for Meta's servers, one user saw nothing. At most a release-day trial |
| **Watching unfinished simulations** ([WU-UCT](https://arxiv.org/abs/1810.11755)) | For slow simulations and many workers. Our threaded tree at four threads is nearly level with one thread at equal simulations; what is lost is time in the tree walk |
| **Restarts, saved choices, clause scores** from logic solvers | Iterative deepening, the hash move and history are these |

## Everything read

**P** = parts, pulled out of the full text by search or by a page reader (method, results, limits). **A** = abstract or search summary only. I read nothing from end to end.

| Source | Read | For us |
|---|---|---|
| [Dynamic evaluation](https://arxiv.org/abs/1709.07432) | P | Basis of idea 1. A small adapted part got 1.13 bits a character against 1.08 for the whole and 1.24 fixed |
| [Neural cache](https://arxiv.org/abs/1612.04426) | P | Same; gain shrinks with a better trained base |
| [Limits of retrieval](https://arxiv.org/abs/2408.11815) | P | Warning: lower loss, not better reasoning |
| [Test-time training for few-shot learning](https://arxiv.org/abs/2411.07279) | P | Up to 6 times the accuracy of fine-tuned baselines on puzzles unlike the training data. Our tree is not unlike it, so expect far less |
| [Policy Gradient Search](https://arxiv.org/abs/1904.03646) | P | Nearest precedent; up to 1,600 iterations only |
| [Nested rollout policy adaptation](https://www.ijcai.org/Proceedings/11/Papers/115.pdf) | P | Mechanism; puzzles without an opponent |
| [Adaptive playouts](https://www.sciencedirect.com/science/article/pii/S0304397516302742), Go | A (page refused) | Over 100 Elo claimed, for playouts we do not have |
| [Policy of Thoughts](https://arxiv.org/abs/2601.20379) | A | Tree search with temporary weights, for language models |
| [Baier's thesis, last good reply](https://ke-tud.github.io/lehre/arbeiten/master/2010/Baier_Hendrik.pdf) | A | Forgetting matters |
| [Compositional embeddings](https://arxiv.org/abs/1909.02107), [mixed dimensions](https://arxiv.org/abs/1909.11810) | P | Idea 2; tables with far more rare rows |
| [Benchmark of light embeddings](https://arxiv.org/abs/2406.17335) | A | Simple combinations lose more at high compression |
| [k-bit scaling laws](https://arxiv.org/abs/2212.09720) | P | Small blocks help, as calculated here too |
| [Maddness](https://arxiv.org/abs/2106.10860), [LUT-NN](https://arxiv.org/abs/2302.03213) | P | Wrong shape |
| [Delta networks](https://arxiv.org/abs/1612.05571) | P | Must be trained in; 45% of the work left without |
| [ReLU strikes back](https://arxiv.org/abs/2310.04564) | P | Have it |
| [Speculative decoding](https://arxiv.org/abs/2211.17192) | P | No spare compute here |
| [TinyLFU](https://arxiv.org/abs/1512.00727) | P | Our cache is large enough |
| [Adaptive insertion](https://www.doi.org/10.1145/1250662.1250709) | A | Same |
| [DBToaster](https://infoscience.epfl.ch/record/178331/files/pvldb2012-dbtoaster.pdf?version=1), [hierarchical queries](https://arxiv.org/abs/1907.01988) | A | Have the first level |
| [CoroBase](https://arxiv.org/abs/2010.15981) | P | Nothing independent to interleave |
| [Interleaving with coroutines](https://infoscience.epfl.ch/record/262464) | A | Same |
| [BOLT](https://arxiv.org/abs/1807.06735) | P | Tried |
| [Context-sensitive profiles](https://lists.llvm.org/pipermail/llvm-dev/2020-August/144120.html) | A | Small and unsure |
| [WU-UCT](https://arxiv.org/abs/1810.11755) | P | Different regime |
| [GIB, partition search](https://arxiv.org/abs/1106.0669); [1996 paper](https://www.osti.gov/scitech/biblio/430660) | A | Needs results that rest on few facts |
| [Quantified solvers](https://arxiv.org/abs/1702.08256) and [their learning](https://ijcai.org/proceedings/2022/248.md) | A | Same; both players' results can be learned, but as exact facts |

Not covered well: superoptimisers and machine-found kernels (our hot loops are hand-written and memory-bound, so I did not go far), parallel solvers, planning.

## How the calculations were made

The shipped `net/nnue.bin` and `net/rel.bin`, evaluated in Python from `net/desc/h1024.net`; 12 positions agree with `scripts/netref.py` to 0.001 points. Positions drawn at random from `val-g19`, loss as in the trainer (half score, half result); 20,000 give 0.01864 ±0.00047 against 0.018481 for the whole file. Intervals are of paired differences.
How often rows are used comes from other random draws of 40,000 to 100,000 positions of the same file, which can overlap the test positions slightly. Changed rows: one random move from 6,000 positions, half the time a capture where there is one, so not the engine's own mix (it measured 6.8 a side).

## Where I am unsure

- **How much retraining repairs.** Every figure on frozen weights is an upper limit of the harm. `kinds` could still come out level.
- "1% of loss is 25 Elo" is a rate from relations only, and loss predicts games poorly.
- Idea 1: whether visit shares at 32 visits teach anything the prior did not already hold. The test answers exactly this. Its bar uses a rough rate between policy loss and Elo.
- The present share of refreshes: I used figures from before the relations.
