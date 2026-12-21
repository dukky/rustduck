# Material-band refresh cost (ideas program, blind agent, 21 Dec 2026)

Net: kb16m-s4 (per-side material experts, 4 bands by faced non-pawn material, edges 7/16/28).
A capture or promotion that moves a perspective's faced material across an edge marks that
perspective for a finny-table refresh in the new band.

## How often (instrumented counters, laptop, fixed nodes, deterministic)
- bench (depth 9): 6.9k band refreshes vs 144.5k incremental perspective updates; 7.6 rows/refresh.
- bench 16: 219k band refreshes (45% of all refreshes) vs 3.97M incremental updates (5.5%); 7.2 rows avg.
- 3M-node searches on 3 middlegames: band refreshes 105k-310k (2.4-7% of perspective updates,
  49-76% of all refreshes); rows per band refresh 7.1-7.6, ~30% of them 9-16 rows.

## What it costs (sample profile, 8 s, middlegame, 1 thread, symbols via split-debuginfo=packed)
`refresh_cached` self time 268 / 5645 samples = 4.7% of search time (king + band refreshes).
Band refreshes carry ~49% of refresh rows in that search, so ~2.3% of time, ~3% with the extra
activation pass. Ceiling for removing the cost entirely with no eval change: ~3% NPS (~2-3 Elo).

## Sticky band (keep the old band after a crossing): eval quality, held-out val-g19
Engine-exact inference (checked: 0/2000 mismatches vs eval_for_side), 40k records (every 25th).
Evaluating a position with the band it would have had with one more faced minor/rook/queen
(exactly what a stale band does after that capture):
- mean |change| 98-135 net units (49-67 search cp), mean signed change ~0 (noise, not an offset),
- score-MSE on affected evals +35% to +68% (band 0: 0.0039 -> 0.0066, band 1: 0.0058 -> 0.0075,
  band 2: 0.0080 -> 0.0111).
The experts are strongly discontinuous at the edges; any sticky/shared-band scheme swaps a <=3%
speed gain for a much noisier eval on ~5-10% of evals. Not tested in games: offline evidence is
strong (consistent over 40k positions and all three edges) and the speed ceiling is small.

## Exact speedup tried
Branch `ideas-bandref-blind-prefetch`: `prefetch_pending` (called right after make_move) now also
prefetches, for a perspective marked for refresh, its finny entry and the rows of the pieces that
differ from the entry's position (cap 16 rows). Bench nodes unchanged (121535). NPS not measured:
laptop shared at load up to ~230, no timing allowed there. Expected at most ~1% NPS.

## Verdict
Drop the idea as a standalone candidate. The prefetch is at best a component for a speed stack,
after an interleaved NPS check on a quiet x86 box.
