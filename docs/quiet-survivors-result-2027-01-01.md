# Quiet moves that survive the captures: the test (1 January 2027)

Tests the proposal of `quiet-survivors-2027-01-01.md`. Branch `quiet-survivors-0101`; the rule is in `src/survive.rs`, off by default (bench 134095), without any oracle code. Tools in `research/quiet-survivors-0101/`.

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
