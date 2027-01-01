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
