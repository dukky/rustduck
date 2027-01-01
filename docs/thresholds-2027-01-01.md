# Training the net at the thresholds the search faced, 1 January 2027

## Answer
**Closed without games. Telling the net which thresholds the search faced adds nothing to teaching it the same positions' values, and a shuffled threshold does as well.** The test sees a planted effect of 3.7%.

Cost of wrong decisions at stand pat and reverse futility (quiet nodes of other games, number of cuts held, judged by our own search of 8,000 nodes, 95% by game; positive = better):

| 0.7M positions from our trees, two seeds | less cost |
|---|---|
| **real thresholds (T) against value alone (V)** | **-0.1% [-0.4, +0.1]** |
| real (T) against shuffled (S) | -0.1% [-0.3, +0.1] |
| control: a planted threshold that the position shows, against V | **+3.7% [+2.6, +4.9]**; against T +3.2% [+2.2, +4.1] |
| weaker plant (15% of thresholds near; real 22%), one seed | +1.5% [+0.6, +2.4] |
| V against the shipped net | +2.2% [+1.5, +2.9] |

| 3.5M positions, five times as many, one seed | less cost |
|---|---|
| real (T) against value alone (V) | +0.6% [-0.3, +1.5] |
| **shuffled (S) against V** | **+0.5% [-0.2, +1.3]** |
| **real (T) against shuffled (S)** | **+0.1% [-0.6, +0.7]**; outside judges +0.5% [-1.3, +2.0] |
| V against the shipped net | +6.9% [+5.1, +8.6] |

With more positions both threshold arms may gain a little on V, but the shuffled one as much as the real one: it is a little more weight on tree positions, paid for on ordinary ones (validation loss 0.018697 and 0.018701 against V's 0.018664). Nothing of it comes from knowing the thresholds.

- **Stronger or other doses do not help:** strength 0.1, 0.4, 3: +0.1, 0.0, -0.2% against V (one seed); the value loss weighted by nearness 0.0%. Thresholds of reverse futility moved by 40 units either way, as another tune would: 0.0%.
- **Two outside engines as judges** (16,431 quiet tree places with their real bounds), small run: T against V 0.0% [-0.8, +0.9].
- At 3.7 Elo for 1% (a figure for size only) the upper end of real over shuffled is worth +0.4 Elo in the small run and +2.6 in the large one; of real over value alone +0.4 and +5.6.
- **Why:** near a threshold this loss is the value loss with a weight, and weighting gains only where a position shows that a threshold is near. The planted case has that, the real one hardly: a real threshold is the value of some other line.

## What is left: V, ordinary teaching from quiet tree positions. Not free either
| V against the shipped net (positive = better) | 0.7M positions, two seeds | 3.5M, one seed |
|---|---|---|
| wrong side at quiet tree places, outside judges | +2.4% [+0.8, +4.3] | **+10.6% [+6.4, +14.8]** |
| squared error there, outside judges | +1.4% [+1.2, +1.7] | +6.0% [+5.0, +6.9] |
| squared error at quiet **game** positions, outside judges | -0.9% [-1.1, -0.6] | **-4.5% [-5.8, -3.5]** |
| validation loss val-g19 (shipped 0.018481) | 0.018524, 0.018523: 0.23% worse | **0.018664: 1.0% worse** |
| the same rate and length on ordinary data only | 0.018484, level; game positions +0.1% [0.0, +0.3] | **0.018581: 0.54% worse; game positions -2.3% [-3.0, -1.6]** |

So V does not just agree with our own search: outsiders see the gain too. But its ordinary loss does **not** stay level, and in the small run the cause is the tree positions, not the fine-tuning. **In the large run about half of the harm is the fine-tuning itself** (ordinary data alone at that rate and length, run afterwards, last line of the table). That is the trade `pos-pilot-1222` and `captures-s1` made on a larger scale. With a fifth of the rate the loss is level (0.018487) and the gain nearly gone (+0.6% by our judge, +0.3% [-0.6, +1.3] by outsiders).
Which side wins in games is open. `captures-s1` had the same signature (wrong side 22% better, ordinary positions worse) and lost 64 Elo, but it taught captures; these are quiet places only. By the condition set for it (ordinary loss level) V gets no games. If anybody wants the sign: 2,000 games at 25,000 nodes of each dose against the shipped net, about an hour and a half on a 4-core server, would show 10 Elo either way. They are kept now, see the next section.

## Games for V: rule, written before the nets are made again and before any game
Coordinator's word, 1 January, on the owner's wish to see the small part of each bet through. Three nets, value only, no thresholds, each 2,000 games at 25,000 nodes a move against the shipped net:

| net | tree positions | samples |
|---|---|---|
| `v-small` | 0.7M, half of each batch (V of the small run) | 1.4M |
| `v-large` | 3.5M, half of each batch (V of the large run) | 7.0M |
| `v-mixed` | drawn from the same 3.5M, a tenth of each batch, ordinary data the rest | 7.0M |

**What the nets are, before any game** (bench on main 32ecbc5d; positive = better, by the two outside engines):

| net | val-g19 | game positions, error | quiet tree, wrong side | bench |
|---|---|---|---|---|
| shipped | 0.018481 | | | 134095 |
| `v-small` | 0.018524 | -0.9% | +2.4% [+0.5, +4.4] | 144495 |
| `v-large` | 0.018664 | -4.5% | +10.6% [+6.4, +14.8] | 126688 |
| `v-mixed` (9.3% tree positions) | 0.018571 | -2.3% | +4.0% [+0.7, +6.9] | 142670 |
| `v-none`, the control: ordinary data only, same length as the last two | 0.018581 | -2.3% | -1.0% [-4.1, +2.0] | 138373 |
| `v-mixed` against `v-none` | 0.05% better | 0.0% [-0.9, +0.8] | **+4.9% [+1.6, +8.4]** | |
| `v-large` against `v-none` | 0.45% worse | -2.2% [-3.5, -1.0] | +11.5% [+7.6, +15.6] | |

**The mixed net did not stay level with the shipped one, but the reason is the recipe and not the tree positions:** seven million samples at a rate of 1e-4 disturb a finished net whatever is in them. Against the shipped net the two long nets therefore start with a handicap that says nothing about the idea.
So `v-none` was kept too, and the fair question for the long nets is `v-mixed` and `v-large` **against `v-none`**. Proposed addition to the rule, before any game, for the coordinator to accept or not: V is closed only if these are under +5 at their upper ends as well.

- **Over +5 with the lower end above zero:** that dose goes on to a proper test on the clock, and into the last stage of the next full net as an idea.
- **Upper end under +5 for all three: V is closed as well.**
- Anything between: reported as open, with its interval. Three nets are three chances: one that just passes is a candidate for the clock test, not a result.
- The warning stays `captures-s1`: better at tree places, worse on ordinary ones, -64 Elo.

## Deviations
- The rule in section 5 would have played games whatever the offline test said. The coordinator changed that at 14:30 UTC: control first, closed if the control is seen and T adds nothing. T's first figure was known then, the control's was not. So "closed" rests on offline grading, by a measure that has failed at choosing between nets. Here it is asked less: whether two nets that differ only in this term differ at all in what the term is for.
- The weak plant, the second seeds, the ordinary-only arm, the outside judges and the larger run were added after the first arms had been graded.
- The weaker plant is seen at +1.5%, under the toy's 2.5%; T itself, never taught it, already has +0.8% [-0.1, +1.6] there, so half of that may not be specific. An effect of a real threshold as weak as that could not be told from nothing by the plants alone; the narrow interval on T against V is what excludes it.
- The first fine-tunes were broken by a wrong clip on the piece rows (`--ft-clip`) and thrown away.
- Two tests of the trainer fail on this branch: they use the padding bytes that carry the thresholds here.
- The large run uses labels that were collected by mistake after I had reported the collection as stopped (until 15:01 UTC, at times over the two threads allowed on the Mac).
- Not tested: a net trained from the start on such labels, and games.

---
# Design, toy and bars, as written beforehand

Section 1 was written and committed before the related branches (value-ceiling-1230, net-gain-1229, self-taught-net-1229, bet-clusters-1231) were read.

## 1. First design, written blind

**What the proposal is, in one line of algebra.** Let f be the net's value, t the threshold carried back to the net's scale (after clock fading, correction history and the margin), y the value of a deeper search. A wrong decision costs about |y - t|. Smooth the decision over the spread s of the offsets
(the same position meets different corrections): the expected regret is |y - t| * P(wrong side), and its gradient in f is **bell((f - t)/s) * (y - t)**. The ordinary squared loss has the gradient y - f. Where the bell is not small, f is close to t, so the two gradients are the same but for the weight:
**training on thresholds is, to first order, ordinary value training with each position weighted by how close its value lay to a real threshold.** So:

- It brings no new information about the position. With unlimited capacity and data both losses have the same answer (the mean, or the median if errors are lopsided), and the gain is nil.
- A gain needs (a) a net too small for its task, so that accuracy can be moved from positions whose decision is clear to those on the edge; and (b) edge positions that can be told from the others by their features. With (a) alone the shuffled control gains as much, as it keeps the spread of f - t.
- Real against shuffled is therefore a test of (b) only: do positions near a threshold look different, beyond score and phase? Against value training it tests (a) and (b) together.
- Second-order parts that weighting does not have: the middle value instead of the mean where errors are lopsided, and a cost that need not be the same for the two mistakes (a false cut loses the value, a missed cut only nodes).

**Arms.** All start from one net, same positions, labels, order, steps. V: value loss. T: value loss + threshold term with the real t. S: the same with t swapped among positions of like static score, phase, kind of node and distance |f - t| kept by swapping the distance, not the raw number. W: value loss with the bell as weight
(tells whether the "decision" part matters beyond the weights). The shipped net is a fourth player: whatever V gains over it belongs to the labels.

**Labels.** One full-window own search of n nodes per position, standing pat and reverse futility switched off at the root only, hash cleared. The value y serves all arms, so V has exactly the same information. An inequality counts only if |y - t| exceeds a noise band measured by repeating a sample with 8 times the nodes.

**Sampling.** Log every n-th stand-pat and reverse-futility test of ordinary searches from fresh own games (kind, depth, t on the net's scale, f), cuts and continuations alike, before any outcome is known. Split by game.

**First kill, offline but about possibility only:** a specialist trained on the threshold term alone, with no duty to stay a good value. If even it cannot make clearly fewer costly errors than V on held-out games, nothing is there to trade. Prediction before reading anything else: V beats shipped a little on
these labels; T beats V by a few percent of the regret; T equals S within noise.

## 2. What the related branches add, and the critique of the proposal

- **The mean is not the net's business.** At quiet tree nodes our own 1,000-node search lies 35 centipawns above the static value (the deeper search finds the mover something to do). The search's margins were tuned with that in place, and moving margins as a whole has lost games (`QsCutMargin` -20, halved margins -13). A net taught these
  labels plainly would mostly learn that shift. So the labels are **recentred**: the mean of (deep - static) is taken out within groups of like value and phase. What a cut is worth is counted from the corrected value the same way. All arms get the same recentred labels.
- **Quiet nodes only.** `pos-pilot-1222` (57 to 62% of its positions had a sound capture) and `captures-s1` (-64 Elo) show what teaching captures costs. Here no position with a sound capture is taught; a few are kept to see what happens to them.
- **The proposal's own arm is nearly a weighting** (section 1). `self-taught-net-1229` measured the ceiling of weighting by a free test: a fifth of the nodes picked by where mistakes cost most, against a random fifth, +22.6 [+4.3, +40.6]. So more than about +20 from this idea is unlikely even in theory.
- **"Missed" cuts are worth +130, "false" ones +50, but a net cannot choose between them for nothing:** with the number of cuts held fixed each missed cut repaired is one false cut less. The regret counts both at their size.
- **A threshold that the hash table settles is no decision of the net** and is not taken: an exact score, a lower bound at or over the threshold, an upper bound under it.
- **Which threshold for reverse futility?** The cut is right if the truth is at least beta, but the rule asks for beta plus a margin. I hold value and truth against the same number, beta plus margin. Otherwise the net would be taught to overstate every position whose truth lies between, and the margin, which is the search's caution, would be undone.
- **Thresholds of one policy.** A threshold is beta plus a margin. Beta comes from the values of other lines, not from the policy; only the margin does. With margins moved by a later tune the same bell lies 20 to 40 units aside. Checked offline: each net is also graded at thresholds moved by 40 units both ways. If its lead vanishes there, it is bound to the policy.

## 3. On paper

- Of quiet decisions 22% lie within 50 net units (25 centipawns) of the real threshold. Cost of wrong sides there and elsewhere: see `look.py`.
- The attack inputs cut the cost of wrong sides by 15% and brought +56 Elo (`net-gain-1229`): about 3.7 Elo for 1%, **if** the gain is of the same kind. (As a measure for choosing nets that figure failed; here it only sets the order of size.)
- Toy (`research/thresholds-0101/toy.py`): a small net learns a wide random net from noisy labels, fresh samples every step.

| Can the position show that a threshold is near? | real threshold | shuffled | value loss weighted by the same bell | value error paid |
|---|---|---|---|---|
| no | -2.4 to -2.9% cost of wrong decisions | -0.8 to +2.9% | -1.4 to -2.5% | +0.2% |
| yes (one input tells) | **-4.5 to -4.8%** | -0.7 to +1.8% | -3.4 to -4.3% | +0.4% |
| no, and the threshold knows the truth nearly | +-0.5% | +-3% | 0% | 0% |

Three sizes of net (85, 92, 98% of the value explained), three seeds. So: the trade exists and is cheap in value, it is small, four fifths of it is the weighting, and it does not grow as the net gets poorer. At 3.7 Elo for 1%: **+9 to +17 if our net were as free to trade as the toy's; my guess for the real one is +0 to +8.**
An outright leap is not in this idea. What could make it more than that is only that our own labels of quiet tree positions teach something new, and the value control gets that too.

## 4. The screen

**Positions.** Self-play of today's engine, 25,000 nodes a move, 8 or 9 random opening plies, its tables kept through a game. `src/thr.rs` takes one asked position in 60 to 150 by a hash of the position, before anything is known of it; once a game; |beta| <= 1,200, |static| <= 1,500; not where the hash table settles the answer.
Label: a search of 1,000 nodes, full window, own small table. Against 8,000 nodes its squared error is 20, the net's 120; 400 nodes: 45, 200 nodes: 60. The same side of the threshold as 8,000 nodes in 96% of cases that differ by 2 hundredths or more.
Cost: about 2,000 nodes a quiet label in all, 5 million an hour on two of the Mac's cores or 4 million on a 4-core server. Held out: other games, labelled with 8,000 nodes as well, which are the judge.

**Nets.** The shipped net, all its weights, fine-tuned: half of the samples quiet tree positions (score only), half ordinary training data with its usual labels (54% Lc0, 46% own; lambda 0.5, WDL skip 4). Batch 16,384, learning rate falling along a cosine, no weight decay. The pieces' rows are written with 16 bits, so that small changes are not rounded away (same play, slower; the relations keep their bytes). The engine and the trainer give the same value to 0.8 units (rounding).

| arm | tree positions |
|---|---|
| V | recentred value only |
| T | the same + MU x expected regret at the real threshold, spread 50 units |
| S | the same with thresholds swapped within 40 groups of value x 8 of phase x 3 of kind |
| W (offline only) | the value, weighted by the same bell |
| plant (offline only) | made-up thresholds: close where the mover has a queen, far elsewhere. T must find this |

## 5. Bars, written 14:11 UTC on 1 January, before any net was graded

**Offline** (cost of wrong sides at the real thresholds with the number of cuts held at the shipped net's, quiet held-out positions, 95% by game). It can show that the instrument works and choose the strength MU (of 0.1 and 0.4 the one with the lower cost). It cannot pass or close the idea, as such measures have misled us before.
- Instrument: with planted thresholds T lowers the planted cost against V by 3% or more, lower end above zero.
- If T is not better than V at all (upper end under 1%), the games are still played, one seed instead of two.

**Games** at 25,000 nodes a move, UHO openings, two training seeds an arm (order of the data), 3,000 games a seed and pair, pooled by opening: T against V, T against S; V and T against the shipped net 2,000 each.
- **PASS:** T over V at least +8, T over S at least +5, both lower ends above zero, and T not below the shipped net (point at or above zero). Then 2,000 games of T against V at 10+0.1, and the plan for the card.
- **CLOSED:** instrument works and the upper end of T over V, or of T over S, is under +5 at fixed nodes. Less than that in a fine-tune is not worth label production for a full net (see the cost below).
- **MARGINAL:** anything else. Then a third seed and 6,000 more games for the pair that is open, if the hours last.
- V against the shipped net is reported on its own: ordinary learning from quiet tree positions with recentred labels, untested so far (`value-more` guessed +0 to +5).

**Doubts about the screen, beforehand.** A fine-tune of 10 to 20 million positions moves a net of 89 million weights only a little; a full run could move it more. Against that: the trade asks for a shift of attention, which is what a short run at a fair rate does first, and the plant shows whether it does.
