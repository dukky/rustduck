# Quiet-history candidates, 21-22 December 2026

Four search candidates against main `bd6eaf12`, all OpenBench, one thread, Hash 256, paired UHO.
None has a credible timed gain, so none is nominated for CI. Elo intervals are 95% from game pairs.

| Candidate (branch) | 200k nodes | 10+0.1 | Depth-16 nodes, 80 UHO roots |
| --- | --- | --- | --- |
| Eval-change history (`search-evaldiff-hist`) | T27 +5.2 [-0.4, +10.8], 4,002 | T29 +0.8 [-5.6, +7.2], 3,078 | -7.5% [-14.3, -0.4] |
| Follow-up history (`search-followup-hist`) | T28 +4.8 [-1.8, +11.3], 3,118 | T30 +1.2 [-2.8, +5.1], 8,004 | -1.5% [-9.2, +6.7] |
| Both (`search-hist-stack`) | not run | T40 +2.5 [-1.5, +6.5], 8,002 | -5.2% [-12.2, +1.9] |
| Capture history in qsearch and ProbCut order (`search-qs-caphist`) | T31 -0.8 [-9.1, +7.5], 1,786 | T32 stopped, 0 games | -1.1% [-7.2, +5.1] |
| Repeat singular extensions (`f8ec83a9` vs `890701ca`) | not run | T23 -7.2 [-18.7, +4.2], 960 of 3,072 | -4.8% [-10.8, +1.6] |

Node changes are paired geometric means with position-bootstrap intervals. The se-repeat node
figure uses its rebase on `bd6eaf12`, `search-se-repeat-cut-r`.

- **Eval-change history:** a quiet move's main history moves with the change in the mover's
  corrected static eval across the move (EvalHist* tunables).
- **Follow-up history:** quiet ordering also reads a table keyed on the side's own previous move.
  November versions lost 10.3 and 16.4 at STC on a much weaker engine.
- Constants were chosen once, not tuned.

## Reading

- Eval-change history made the tree about 7.5% smaller at depth 16 with no measurable timed gain.
  Another case where nodes to depth did not predict strength.
- The stack is the best of the set. Its interval includes zero, and it was the best of several
  looks, so the point estimate is probably high. A small gain is not ruled out.
- T23 is inconclusive: it was stopped at a third of its planned games.
- Game counts were not all fixed in advance: T28 and T23 were stopped early, T31's cap was cut
  after a look at a negative score, and T30 and T40 were extended to 8,000. Treat the intervals as
  approximate.

## Checks on the 21 December se-repeat note

Recomputed from its raw files or rebuilt: held-out saving -8.07%, development -0.08%, bench 17
-10.3% (5,486,899 to 4,921,422), and test 11's game counts. All match. The tactical move judgements
were not rechecked.

## Move picker

Counts on bench 16 (3.23M nodes): 1.65 selections and 17 entries scanned per node, 2.6 quiets
scored per node (24 per scoring pass). This suggests repeated best-move selection is the smaller
part of `MovePicker::next`. Cycles were not measured.
