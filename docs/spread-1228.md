# Spread 1228: scores as a distribution. Bars fixed 28 Dec 2026 22:55 UTC, before any result
Loss = win-chance points (logistic, 300 cp) against the best candidate, judged by separate cold searches of 1M nodes. One root per book line; intervals by root.
Budget 100k nodes. Ordinary search also at 12.5k..400k for the curve loss(nodes); "nodes needed" = where that curve reaches an arm's loss, divided by the arm's nodes.
- Settings are chosen on roots 3000-3399 only, on arm (iv), so that the ceiling gets the best chance; reported on other roots.
- PASS: (iv) true sizes needs <= 50% of the ordinary nodes for the same loss, interval clear of 1; and (iii) forecast sizes keeps >= 1/3 of (iv)'s gain.
- CLOSED if (iv) misses that. Early no: on the first sample, the interval of (iv) rules out 50%.
- Controls that must say no: (v) sizes shuffled between leaves; (ii) one size. Planted effects that must show: true size AND sign ('x'); ordinary at 2x nodes.
- Step 1 bar for "size can be forecast": held-out Spearman >= 0.3 beyond one size for each depth, or log-likelihood gain >= 0.03 a position over depth alone.
True size = |leaf value - separate cold 100k-node search of that leaf|; not charged to the arm. Two arms with the same rule differ only in the sizes.
