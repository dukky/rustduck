# Quiet moves that survive the captures: the test (1 January 2027)

Tests the proposal of `quiet-survivors-2027-01-01.md`. Branch `quiet-survivors-0101`; the rule is in `src/survive.rs`, off by default (bench 134095), without any oracle code. Tools in `research/quiet-survivors-0101/`.

**Closed again, 2 January:** the mended form had +8.1 [+2.5, +13.6] at 100,000 nodes (4,012 games) for 4.3 to 4.7% of time; the price cannot come down to 2% with the same trees, as the net part of the questions alone is 1.9%. Figures: docs/keep-survivor.md on `keep-survivor-fast-0102`.

**Reopened for one match, 2 January 02:50 UTC:** points 1 and 2 of the closing note were checked. The side effect was a real fault (85 of 200 positions off main's tree with the gate shut) and is mended; the gate does keep 70% of the same moves in play. See docs/keep-survivor.md on `keep-survivor-exact-0102`.

## Closing note (2 January 2027)
**Closed by the rule fixed beforehand. The idea is real at fixed nodes, but no affordable form kept enough of it.** Form for depth 2 and 3 with the child's hash entry (1756812d): +4.0 [-1.6, 9.6] at 100,000 nodes, 4,024 games, where +9 was asked.

| | 25,000 nodes | 100,000 nodes | 10+0.1 |
|---|---|---|---|
| asked about every pruned quiet | +25.4 [19.2, 31.6] | +15.9 [10.2, 21.5] | not played: 1.6 times the time |
| the same from depth 2 on | +21.9 [14.7, 29.2] | **+19.8 [14.3, 25.4]** | not played |
| first patch, caaf166b | +15.3 [9.1, 21.6] | +4.9 [-1.6, 11.5] | -3.5 [-8.3, 1.2] |
| second patch, 1756812d | not played | **+4.0 [-1.6, 9.6]** | not played |

### The puzzle: gates that find 42% and 68% of the good moves kept a quarter of the gain
"Expected" is the share found times the ungated gain; the gap's interval counts the errors of both matches.

| form | share found | expected | got | gap |
|---|---|---|---|---|
| first, 25,000 nodes | 43% | 10.9 | 15.3 | -4.4 +- 6.8 |
| first, 100,000 | 42% | 6.7 | 4.9 | 1.8 +- 7.0 |
| second, 100,000 | 68% | 13.5 | 4.0 | **9.5 +- 6.8** |

So there is one unexplained case, not two: the first patch gave what its share foretold. In the second the gap is real unless the ungated figure was lucky.

**Is the gain in the questions themselves? The data speak against it.** With the questions asked and the answer ignored (OB 237) the result was -7.3 [-16.0, 1.4]: warm table entries do not pay even for the nodes they cost. The values asked from the net do not touch the tree at all, apart from a cache of values that come out the same. So gated and ungated differ in which moves they keep, and in two things that I did not isolate:

1. **A side effect of the gated forms, in the code.** To save time they throw out the refused moves in one pass and raise the node's upper bound (`best`) at that moment. Main, and the ungated form, go move by move and often leave that bound alone, because by then the move count prunes first. This happens at futile nodes where killers or checks are left to search, whether or not a question is asked. With a gate that never opens the tree of the first switch form was not main's (1,000,818 against 1,039,898 nodes on bench 13). I saw this, called it harmless, and never played it. Its worth in Elo is unknown, and it is in every gated form, those with a good result at 25,000 nodes too.
2. **The label weighs all good moves alike.** A gate finds the moves whose value could be foreseen. Those it misses are the surprises, where the static value was furthest from the truth, and they may be worth more each. Also, at depth 2 and 3 "good" was checked only at the move's ordinary depth. This fits the gap but is not shown by any figure here.

Not checked either: how often the second form really keeps a move in play, against the ungated one. The 68% comes from logs in which the table of gains had been taught by another gate, and its two thresholds were chosen on those same logs (576 good moves). For the first switch forms I did count this on the bench; for the two patches I did not. That was an omission.

### What would have to be true for a reopening
1. With the gate shut, the patch plays main's tree node for node (bench 134095), so the side effect is gone.
2. In play, on the same positions, it keeps about two thirds of the moves that the ungated form keeps, as the logs say.
3. After that it reaches +13 or more at 100,000 nodes, at no more than 4% of time; or a question to the net costs about a fifth of today's price, so that no gate is needed.

Points 1 and 2 need no games: an hour or two of work. If either shows a fault, one match of 4,000 games at 100,000 nodes is fair. If both hold, the gain sits in the surprises and this way is closed for good. My guess: 15% that it ends in a patch.

**Left over for others:** the truth file (`results/pruned-truth.txt.gz`), the loggers (`gatelog.patch`, `gatelog2.patch`), the gain table as a cheap sign (0.2 to 0.3% of time), and the child's hash entry, the best new sign found.

## State on 1 January, 19:30 UTC
**Keeping one pruned quiet that survives the captures (K) is worth about 25 Elo at fixed nodes, and this does not shrink with depth. On the clock the first gated form gives nothing yet: it kept about half of the gain and cost 5 to 6% of the time.** The bet stands or falls with the gate.

| arm | nodes a move | games | Elo, 95% by pair | where |
|---|---|---|---|---|
| **K, all nodes counted** | 25,000 | 4,000 | **+25.4 [19.2, 31.6]** | OpenBench 235 |
| **K, all nodes counted** | 100,000 | 1,264, still playing | **+24.8 [14.9, 34.7]** | 242 |
| control S: as many kept, chosen by the child's value | 25,000 | 4,000 | +12.6 [6.4, 18.8] | 236 |
| control T: captures asked, answer ignored | 25,000 | 2,000 | -7.3 [-16.0, 1.4] | 237 |
| K, probes free | 25,000 | 800 | +33.1 [19.5, 46.8] | madrid |
| R (one ply back) / W (bonus taken away) | 25,000 | 600 each | +3.5 [-12.9, 19.9] / +4.6 [-12.1, 21.4] | madrid |
| gated K, margin 30, all counted | 25,000 | 3,000 in three sets | +14.6, +8.7, +14.6, each about +-12.5 | madrid |
| margin 15 | 25,000 | 3,000 | +3.1, +21.2, +9.4 | madrid |
| margin 0 | 25,000 | 2,180 | +10.8, +16.3, +19.3 (180 games) | madrid |
| margin 15 on the clock, 10+0.1 | - | 884, still playing | -4.7 [-16.3, 6.9] | 241 |

- K beats both controls: half of it is the captures' answer (K minus S +13, interval about +-9), not just keeping more moves. The bar of "no leap" (upper end under +15) is not met; what it is worth in play depends on the price.
- The three margins cannot be told apart (all near +12); margin 0 is the cheapest. So margin 15 on the clock was not the best choice.
- **Where the time went**, instructions a node over 60 positions of 300,000 nodes against main (steady to 0.1%): the switches 0.7%, sorting out refused moves and the table 1.3%, the questions 2.1% (margin 0), 5.1% (15), 8% (30). One question is about 5,000 instructions: the net.
- **Better gate, offline** (2.0M pruned quiets, 6,590 worth keeping, half to fit, half to read). Found at 3% and 5% asked: static value + gain 27 and 37%; without losing exchanges 33 and 40%; with escape and new attack 34 and 47%; boosted trees on all signs 40 and 51%. A gain by from-to or by the previous move adds nothing. At depth 4 and more: 12 of 119,000 worth keeping, so the rule ends at depth 3.
- **Next form:** `keep-survivor-0101`, constants instead of switches, the better gate: 4.0% more instructions than main in all, 42% of the good ones found against 37% at margin 0. Its bar is in docs/keep-survivor.md there.

# Rules, written before any result (1 January, 14:15 UTC)

## Criticism of the proposal
- **Today's reductions already use the sign's first half.** A quiet whose child value clears alpha by -13 is reduced 1.3 plies less (`LmrChildEval1024`). Only such moves can pass the captures, so the proposal gives a second bonus to moves that have one. What captures add is mostly the other answer: which of these moves do NOT deserve the bonus. So a third arm: **W**, a move refuted by the captures gets its 1.3 plies back as reduction. It also saves nodes.
- The archive replay is about roots with a clearly best quiet, every move scored; the rule meets mostly nodes where nothing is missed. The limit test's +131 for skipping came with about 95% right ranking; the captures sign reached that only together with all other knowledge.

## The rule
Null window, not in check, no singular question. The move is made; if the child's corrected value (tightened by its hash entry) already rules it out, no probe. Otherwise quiescence of the child, null window.
- **R**: from depth 5, the first reduced non-checking quiet of a node that survives gets one ply back (once a node).
- **K**: the first quiet that the move count or futility would drop and that survives is kept (once a node).
- **W**: from depth 5, a quiet with the child value bonus that the captures refute loses it (1,336/1024 ply).

## 1. Diagnosis, no games
25,000-node searches of positions from our games, one node in 8 logged, nothing changed in play. "Missed today" = the engine's own treatment (reduced and failed low, or pruned) and a fresh unreduced search of the move by a second engine with its own tables beats alpha. The first survivor of each node against, at the same number of rescues: the child's value, its raw value, history, chance. Intervals by game.
**The sign carries news** if its rescues are right at least 1.25 times as often as those of the best other sign, lower end over 1. Games are played either way.

## 2. Free rule, games
Probe nodes not counted, added depth paid. 25,000 nodes, arms R, K, R+K, W against the plain engine in the same binary; control S: as many rescues, chosen by the child's value (margin set by counts before its games, on positions); control T: probes asked and ignored (only warms the tables). Aim 4,000 games an arm, on OpenBench if possible.
- **No leap** if the best arm's upper end is under +15. **Goes on to 100,000 nodes** if an arm is at least +5 with its lower end above 0 and better than S and T by its point.
- Confirmation at 100,000 with other openings: at least 4,000 games, lower end above 0. Then the paid form, its speed, and timed games.

## First results and the price of a gate, written before any game of a gated form (15:10 UTC)
Diagnosis (1,500 searches, `results/diagfit2.txt`): the sign carries news. R: 8.1% [6.0, 10.0] of its rescues right, 3.0 times [1.9, 5.6] as often as by history, but it finds 2% of the misses. K, depth 2-3: 51% right against 19% by the child's value, finds 22%.
Games at 25,000 nodes, probes free, development openings: K +33.1 [+19.5, +46.8] (800), R+K +34.4 [+20.7, +48.3] (800), control S for K +12.2 [-3.2, +27.6] (600).

**Price.** The plain K asks the net 0.8 times for each counted node and took 1.9 times as long on the bench (one run), so one question costs about one node-time, the handling of the lists included. Assumed: 10% of time is worth 8.5 Elo; of the gain at 25,000 free nodes 60% is left on the clock (20 Elo at a full share).
For a gain of twice the cost, a gate that keeps the share s of K's gain may cost at most 12% x s of the time: **5% of time, or 0.05 questions a node, at s = 0.43; 9% and 0.09 at s = 0.8.** Under s = 0.25 the rest is too small to be worth the code (5 Elo before costs).
**Gate G:** static value + lately gained by this piece on this square (768 entries, learnt from every child valued) + margin over alpha. Counted on the bench positions against the plain K: margin 0 asks 0.052 a node and acts 177 times instead of 306 (58%); margin 30 asks 0.092 and acts 249 times (81%). Expected share of the gain: about 0.5 and 0.75, if all survivors count the same.
So both lie near the price at twice the cost. Speed work has to come from not sorting the moves that the gate refuses.
**Bar for the gated form:** fixed 25,000 nodes, all nodes counted, at least half of the plain form's gain; then on the clock at least +3 with the lower end above 0 before it is proposed as a patch.

**The gate improved by counts, before any of its games (15:20 UTC):** captures no longer teach the table of gains. Against the plain K (306 rescues on the bench): margin 0 asks 0.030 a node and acts 146 times (48%), 15 asks 0.051 and acts 208 (68%), 30 asks 0.073 and acts 231 (75%). Before: 175, 217 and 239 rescues for 0.052, 0.070 and 0.091. By the price above: 3% of time for half, 5% for two thirds.
The tables of `skip-guide-0101` keep 57% at 7% passed on their own set, at a tenth of the speed; not comparable one to one, but no reason to add them now.
Games: margins 30, 15, 0 at 25,000 counted nodes on madrid; margin 15 on the clock (10+0.1) on OpenBench, 8,000 games. Review: two small faults in the sifting, both repaired, play with the switches off unchanged.
R alone: +3.5 [-12.9, +19.9], 600 games: dropped as a part of its own unless the timed K leaves room for it.
Note: a pawn's capture still teaches the gains (the test is "clock at 0 and not a pawn", so that pawn moves do); OpenBench 241 plays this form. Added to the plan: time a node against the base in side-by-side pairs (`timing.py`), to choose the margin if 241 ends near zero.

## Last try (2 January): what fades in long searches?
`keep-survivor-0101` (caaf166b): 10+0.1 **-3.5 [-8.3, 1.2]**, 5,396 games, closed; 25,000 nodes +15.3 [9.1, 21.6]; 100,000 nodes +4.9 [-1.6, 11.5]. Ungated K at 100,000 nodes, final: +15.9 [10.2, 21.5].
Logs of 418 fresh positions at 25,000, 100,000 and 300,000 nodes (`gatelog2.patch`, `long.py`, `results/long.txt`): the moves worth keeping get rarer (2.7, 2.3, 1.8 for 1,000 nodes), the gate finds 43, 42 and 38% of them. Gain table, depth limit, margin: the same at all lengths; a refit at 100,000 is no better at 300,000 than the fit at 25,000.
New signs: node's entry and type +1, histories and other gain tables +2, approximate reply check 0 to +1, **the child's own hash entry +7** points found at 3% asked. Gate alone without a question, as many kept: 8% right against 69%; rejected.
**Rule set before the next games:** ungated K from depth 2 on, 100,000 nodes, 4,000 games. At +13 or more: a gate for depth 2-3 with the child's entry, which must then reach +9 at 100,000 nodes for at most 4% of time. Under +13: the bet is closed.
**Depth 2 and 3 alone, ungated, 25,000 nodes, all counted: +21.9 [14.7, 29.2], 3,000 games** (other openings). The gate does better there: with the child's entry 64% found at 4% asked, 73% at 6% (100,000-node searches, trees no better). Form with that gate: `keep-survivor-d23-0102`, +3.7% instructions a node. It waits for the rule above.
