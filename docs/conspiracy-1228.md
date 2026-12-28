# conspiracy-1228: bars, fixed 28 Dec 2026 22:45 UTC before any result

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
