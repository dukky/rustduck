# best-first-1228: bars, fixed 28 Dec 2026 before any result
Loss = win-chance points (logistic, 300 cp) against the best candidate, judged by separate cold searches of 2M nodes a move (ceiling) or 1M (live).
Ceiling (400 roots, one per book line, six root moves, tree of 6x4x3x3, budgets 500..128k):
1. RAW (the brief): least cost of any allocation whose minimax picks a move no worse than ordinary-N's: pass if <= 25% of N; closed at >= 50%.
2. WHERE, not WHEN: that cost must be at most half of the ordinary search stopped with the same hindsight, and half of random order with the same hindsight.
3. NOT LUCK: allocation chosen on searches A, values taken from repeated searches B (evals +-3 cp noise): smallest budget whose loss is <= ordinary-N's must be <= 25% of N. Control: the same for a random other target move must do clearly worse.
Idea stays alive only with 1 and 3; 2 says how much belongs to the top tree and not to time management.
Live rules (N = 100k, then 1M), half the positions to choose settings, other half to report: a rule passes when its loss minus ordinary's is <= 0 with the interval's upper end under a quarter of the 50k->100k gain. Controls: never splitting must equal ordinary; random leaf and equal shares; planted effect: ordinary at 2N must show as better.

## Result, 29 Dec 2026 00:10 UTC: closed
Every arm of a run had the same total nodes and the same stopping rule (fixed nodes). Loss in win-chance points, minus ordinary; 95% by root, one root per book line.

| Arm | 100k nodes, 1,700 held-out roots | 1M nodes, 400 roots (judge 3M) |
|---|---|---|
| ordinary, half the nodes | +0.244 [+0.152, +0.336] | +0.011 [-0.056, +0.079] |
| ordinary, twice the nodes | -0.119 [-0.191, -0.048] | -0.035 [-0.107, +0.038] |
| best-first minimax, tree of about 10 | +0.093 [+0.017, +0.169] | +0.011 [-0.055, +0.077] |
| value of information, tree of about 8 | +0.032 [-0.043, +0.106] | -0.003 [-0.088, +0.081] |
| value of information, tree of over 100 | +0.348 [+0.231, +0.465] | +0.230 [+0.109, +0.350] |

The 1M level cannot tell half from double the nodes, so there only the losses of the large trees mean something.
Ceiling with cold histories (157 roots, target 100k): perfect spending 4.6% [2.9, 6.3], ordinary search with the same hindsight stop 6.3% [3.5, 9.1],
random order 19.3% [15.0, 23.7]. Bar 1 passed, bar 2 failed. Bar 3 is not usable: plans for WRONG moves repeated at 69-77% too, so the plan knows the move, not where to look.
A first version kept histories between searches A and B and leaked A's knowledge into B; those numbers are discarded.
Conspiracy rule (from conspiracy-1228; 660 tuning roots): best of seven settings +0.075 [-0.068, +0.217]; no better than value of information.
Tools: tools/best-first-1228; `bfroots`, `bfcurves`, `bflive` in src/bestfirst.rs.
