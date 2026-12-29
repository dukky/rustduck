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

## Results (29 December, 04:00 UTC): the bar was not met

Against main at 25,000 nodes a move, 600 games each (logistic Elo, 95% by opening pair):

| Reverse futility off, and in the slot | Elo | Share of the loss won back |
|---|---|---|
| nothing | -89.4 [-106.6, -72.5] | 0 |
| best of evolution (third version, `2,d,-354,delta,*,max,th,-30,*,-,>`) | -76.5 [-94.6, -58.8] | 14% [-11, 40] |
| best random formula (`e,447,-`) | -69.2 [-86.7, -52.1] | 23% [-2, 47] |
| evolution started from `e,200,-` (`e,485,-`) | -76.5 [-94.5, -58.9] | 14% [-11, 40] |
| planted by hand: `e,60,d,*,-` | -8.1 [-26.0, +9.7] | 91% [71, 111] |

- Three versions of the evolution were tried; versions two and three were written after seeing the one before. Version 1 used 5,000 nodes only and its
  first seed's winners did harm at 25,000. Version 2 stayed in one family. Version 3 gave families equal shares. None beat random formulas.
  Not equal effort: version 3 had 3 core hours and 556 formulas, the random arm 2 core hours and 707.
- Evolution with random fitness: -130 [-161, -100] at 5,000 nodes (300 games), against -94 [-125, -64] for nothing in the slot.
- Fitness against games, rank correlation: 24 rules over the whole range at 5,000 nodes, unseen positions 0.93 [0.82, 0.97], better half 0.71 [0.34, 0.94].
  Nine of the best formulas at 25,000 nodes: 0.77 [0.03, 0.95] on unseen positions, 0.18 [-0.48, 0.78] on the positions they were selected on.
- Random formulas that fire like `e > 60 d` (overlap 0.9 on synthetic nodes, `tools/dens.py`): 2 in 200,000. Overlap 0.8: 1 in 2,000.
- All present rules on: 24 hand-written rules, none clearly better in the fitness (3,766 positions), three clearly worse; the best (`RuleExt=chk,hist,0,>,*`)
  -5.2 [-21.7, +11.3] in 600 games. Evolution of the reduction slot, 319 formulas: best +4.1 [-11.2, +19.3]. No random arm here.
- The reduction slot adds after rounding to whole plies, so corrections under half a ply do nothing: two of the eight hand-written ones had no effect at all.
- Not run: the hidden improvement of 5 to 10 Elo, because the 84 Elo rule was not found.
