# conspiracy-1228: bars, fixed 28 Dec 2026 22:30 UTC, before any result

Loss = win-chance points (logistic, 300 cp) against the best candidate move, judged by separate cold 1M-node searches of each.
One root per book line; intervals 95% by bootstrap over lines; half the lines to fit and choose, the other half to report.

**a. Forecast.** Ordinary cold search of 100k nodes. Primary label: its move differs from the move after 1M nodes.
Second label: the 1M judge puts its move at least 2 points behind.
Baseline = gap to the second move (given a separate 30k search for free), stability of the best move, its share of nodes.
With = baseline + conspiracy signals (classical count; probability with learned error spread, sibling correlation 0 / 0.1 / 0.3 / 1, leaves at depth 0, 4 or 8).
PASS: held-out AUC higher by at least 5 points on the primary label, interval above zero. Also reported against a stiffer baseline with the score trend.
Controls: conspiracy signals shuffled between positions must add nothing (interval contains 0, below +1); a planted signal
(the label, right 70% of the time) must be found; the instrumented search must visit the same nodes as the plain one.

**b. Where to search.** Top tree over small ordinary searches (the frame of best-first-1228), the next search goes to the most likely conspirator per node of cost.
Nodes needed for the loss of an ordinary 100k search. PASS: node ratio <= 1.0, upper end of the interval <= 1.15. Half or fewer: suspect a fault.
Controls: random leaf must be worse; never splitting must equal ordinary; ordinary at 200k must show as better.

**By-product, one test:** P(decision changes) as a stopping rule against the baseline signals as a stopping rule, same mean nodes, loss compared.

## Result, 28 Dec 23:20 UTC: closed at bar a

3,400 roots, one per book line; 1,700 to fit and choose, 1,700 to report. The 100k move differs from the 1M move at 22.9%.

| Held-out AUC, points | move changes by 1M | loses >= 2 points |
|---|---|---|
| Baseline (gap, stability, node share) | 83.3 [81.2, 85.3] | 80.6 [77.7, 83.5] |
| Conspiracy signals alone | 74.4 [71.8, 76.9] | 72.9 [69.3, 76.6] |
| Gain from adding all of them (bar: +5) | **-0.3 [-1.0, +0.6]** | +0.4 [-0.8, +1.6] |
| Gain from the best two only (chosen on the fitting half) | -0.2 [-0.7, +0.4] | +0.3 [-0.1, +0.7] |
| Control: shuffled | -0.5 [-1.0, 0.0] | -0.4 [-1.5, +0.8] |
| Control: planted (label, right 70%) | +3.6 [+2.5, +4.9] | +4.3 [+2.0, +6.6] |

With only the gap the search itself knows (no extra 30k search) the baseline falls to 78.1 and the gain is still +0.4 [-0.9, +1.9].
That variant and "best two only" were added after a look at 1,500 of the roots; the main row was not changed.
Stopping rule at a mean of 50k of 100k nodes: loss +0.052 [-0.015, +0.124] points with the signals against without (no gain).
Classical counts: AUC 41-49, near always 1: some single leaf can always overturn the root. Error of a value is only weakly
predictable (rank correlation 0.2-0.4 within a depth). Instrumented and plain searches gave identical results on 20 roots.
The conspiracy rule for a top tree is written (`c` and `n` in src/bestfirst.rs) but was never run: bar b was not tested.
