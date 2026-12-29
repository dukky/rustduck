# Spread 1228: scores as a distribution. Bars fixed 28 Dec 2026 22:55 UTC, before any result
Loss = win-chance points (logistic, 300 cp) against the best candidate, judged by separate cold searches of 1M nodes. One root per book line; intervals by root.
Budget 100k nodes. Ordinary search also at 12.5k..400k for the curve loss(nodes); "nodes needed" = where that curve reaches an arm's loss, divided by the arm's nodes.
- Settings are chosen on roots 3000-3399 only, on arm (iv), so that the ceiling gets the best chance; reported on other roots.
- PASS: (iv) true sizes needs <= 50% of the ordinary nodes for the same loss, interval clear of 1; and (iii) forecast sizes keeps >= 1/3 of (iv)'s gain.
- CLOSED if (iv) misses that. Early no: on the first sample, the interval of (iv) rules out 50%.
- Controls that must say no: (v) sizes shuffled between leaves; (ii) one size. Planted effects that must show: true size AND sign ('x'); ordinary at 2x nodes.
- Step 1 bar for "size can be forecast": held-out Spearman >= 0.3 beyond one size for each depth, or log-likelihood gain >= 0.03 a position over depth alone.
True size = |leaf value - separate cold 100k-node search of that leaf|; not charged to the arm. Two arms with the same rule differ only in the sizes.

## Test fixed 29 Dec 00:20 UTC, before it ran (roots 0-1999, never used for settings or for the forecast)
Void: settings runs `tune` and `tb` (the arms shared a hash salt; later arms found the entries of earlier ones). Clean settings runs: `tc`, `td` (roots 3000-3399); forecast fitted on `tc`'s leaves.
Arm code: size, pick, shared part 0.4, decay 0.85, start, split, multiplier, stop below, budget share.
- (iv) P = pm .03 .005 1 .02. (iii) F = fm .1 .02 .4 .02, the best of eight forecast settings. (ii) one size: C with P's settings, C2 with F's. (v) S = P's settings, sizes shuffled. (vi) I = P with no shared part. X = P with size and sign.
- Same stopping rule in the ordinary search: PO with true sizes, FO with F's forecast. N = pm .1 .005 without stopping (where to search, alone).
- Graded: D75, D50, D25 = that share of the true size (in logs), the rest from the forecast.
The bars above apply to P and F. "A third of the gain" is measured in log2(nodes needed). Extra reading, not a bar: P must also beat PO, or the gain is stopping, not the tree.

## Second test, fixed 29 Dec 02:55 UTC before it ran (2,000 new roots, other seed, book lines of the first set removed)
Why: in the first test (`te`, stands as it is) the planted effect X was weak (0.65 [0.42, 1.25]): the tree could stop while "one of the other moves" looked best, without knowing which. Now it goes on until the move is known. Forecast arm retuned with that fix (run `tf`, roots 3000-3399, eight settings).
- Same bars. P, X, S (shuffled), C (one size), I (no shared part) = .03 .005 1 .02. F = fm .1 .05 .4 .02; CF = one size with F's settings; Fu = F, playing the surer of moves within one point.
- PO, FO: ordinary search stopping by the same rule. T.25, T.5, T1: today's clock rule (stability, score drop, node share) with nodes for time.
- Graded oracle, correlation of the forecast's log size with the true one r: with F's settings 0.4, 0.55, 0.7, 0.85; with P's 0.7, 0.85, 0.95. The better setting at each r counts.
- Reading that decides what is worth building: nodes needed against today's clock rule, not only against fixed nodes. An arm must be clear of 1 there.

## Result, 29 Dec 05:10 UTC: closed
Nodes needed for the same loss, share [95%], 2,000 roots each; second column against today's clock rule (nodes for time).
| Arm (second test) | vs fixed nodes | vs clock rule |
|---|---|---|
| P true sizes | 0.11 [0.08, 0.15] | 0.24 [0.19, 0.30] |
| F forecast | 0.88 [0.70, 1.09] | 1.51 [1.19, 1.99] |
| C one size | 2.36 [1.63, 3.37] | 4.11 [2.74, 6.70] |
| S shuffled | 1.30 [0.87, 1.84] | 2.29 [1.42, 4.11] |
| I errors independent | 0.20 [0.14, 0.27] | 0.37 [0.28, 0.48] |
| X size and sign | 0.03 [0.02, 0.04] | 0.06 [0.05, 0.08] |
| PO / FO ordinary, spread stopping, true / forecast | 0.63 [0.52, 0.74] / 0.85 [0.68, 1.08] | 1.21 [1.01, 1.41] / 1.48 [1.21, 1.92] |
| oracle r 0.4 / 0.55 / 0.7 / 0.85 (F's settings) | 0.80 / 0.67 / 0.56 / 0.34 | 1.44 / 1.23 / 1.03 / 0.66 |
| oracle r 0.7 / 0.85 / 0.95 (P's settings) | 0.67 / 0.33 / 0.18 | 1.17 / 0.63 / 0.37 |

First test (before the fix of unresolved "other moves"): P 0.28 [0.17, 0.45], F 1.04 [0.78, 1.38], C 2.35, S 1.26, I 0.35, X 0.65 [0.42, 1.25], PO 0.55, FO 0.89.
F keeps 0.06 [-0.04, 0.16] of P's gain (bar 1/3). Playing the surer of near-equal moves: loss +0.021 [+0.001, +0.045].
Forecast against true size: correlation of logs 0.37. Computed after the test: a net that knew every leaf's spread exactly would reach about 0.54 if errors are Gaussian given the spread, 0.29 if Laplace, 0.67 if uniform (`sp_lim.py`); the size of one realised error is mostly chance.
Limits: 100k nodes only; leaves judged at 100k, moves at 1M; one combination rule, tuned on 400 roots.
