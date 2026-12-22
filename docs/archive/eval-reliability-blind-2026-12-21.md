# Learned eval reliability scaling pruning margins (blind agent, 21-22 Dec 2026)

**Verdict: drop this version.** The learned prediction beats cheap hand features
offline on one target, but gave no measurable Elo at fixed nodes and costs about 3% NPS.

## Built
- `ideas-uncertainty-blind-head` (tested at 03963fc4, bench 115743): 64 weights on the
  NNUE head's hidden activations plus a per-bucket bias and two |eval| terms, ridge-fitted
  with the net frozen. Predicts p = ln(1 + |depth-8 - depth-1 score|). RFP and per-move
  futility margins are multiplied by exp(0.5 (p - mean)), clamped to [0.5, 2]. The value is
  kept in 5 spare eval-cache bits; a TT eval with no cached level gets the neutral level.
- `ideas-uncertainty-blind-cheap` (641c73b4, bench 116126): same target, scale and sites,
  predicted from |eval|, hanging pieces, material, imbalance and 7th-rank pawns. Not played.
- `ideas-uncertainty-blind-tools`: `uncdump` / `uncsample` and the fit tool.

## Offline (Spearman; naive 95% intervals)
72k training rows from L1008, 61k held-out rows from val-g19, both sampled from the search
tree (non-PV, depth <= 7); label searches are fixed depth, 16 MB hash.

| Target | abs(eval) only | cheap | learned | both |
|---|---|---|---|---|
| abs(depth 8 - depth 1) | 0.259 | 0.325 +-0.007 | 0.356 +-0.007 | 0.371 |
| abs(depth 8 - static eval) | 0.189 | 0.626 +-0.005 | 0.384 +-0.007 | 0.653 |

- On the target as briefed (error against the static eval) hanging pieces dominate and the
  learned readout loses clearly. It wins only once immediate captures are resolved.
- That second target was picked after seeing four targets on the held-out set, so its
  advantage is somewhat optimistic. About 10 rows share a root, so intervals are too narrow.
- The engine used weights from an earlier 8.6k-row fit (0.341 against 0.293 for cheap on
  8.8k held-out rows), not the 72k-row fit.

## Games
OpenBench 38, 200k fixed nodes, Hash 256, UHO, against a33c9423, 3,000 games:
**-0.3 Elo [-6.8, +6.1]**, pentanomial [5, 375, 753, 352, 15].
Dev/base NPS in that test was 0.95-0.98 on every machine. This is below the bar for a timed
test (lower bound > 0, or point >= +5).

## Not tested
One strength (k = 0.5), one pair of sites, one symmetric target. RFP is hurt by evals that
are too high and quiet futility by evals that are too low, so a signed target per site is the
natural next version. The interval does not exclude a gain of a few Elo.
