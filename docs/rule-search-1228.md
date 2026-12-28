# Can a program find search rules by itself? (28 December 2026)

Research branch, never merged. Formula slots in `src/rulevm.rs`; tools in `tools/{gen,gp,check,pick}.py`.

## Fixed before any result (22:40 UTC)
- Reverse futility off. The slot returns the static value when f > 0; razoring and everything else stay on. No depth limit and no hint is given.
- Fitness: loss a move (expected score) at a fixed number of nodes on 2,400 positions, each from its own opening line,
  every legal move valued beforehand by main; asynchronous halving at 150, 600 and 2,400 positions.
- Arms with equal time: evolution (2 seeds), random formulas (2 seeds), evolution with random fitness (same number of formulas).
- One finalist an arm: best eight by fitness, rechecked on unseen positions at two node counts. Finalists play main at 25,000 nodes a move on unseen opening lines.
- Bar: evolution wins back at least two thirds of the Elo lost by switching the rule off, and its interval lies clear of the random arm's.
- Rank correlation of fitness with games over about 20 rules at 5,000 nodes a move, over all of them and over the better half.
