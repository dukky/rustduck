# Explicit piece-pair term for the NNUE (ideas program, blind agent, 21 Dec 2026)

Research branch `ideas-pairs-blind-rel`; not for merge. Verdict: **drop** (evidence: moderate, residual probe; no games).

## Design
A scalar added to the net output: `eval += s_b * sum_{i<j} R[kind_i, kind_j, dr, |df|]` over unordered piece pairs,
kinds own/their x 6 (side-to-move relative), rank offset and |file offset| (left-right symmetric), 8,688 weights,
per-output-bucket scale `s_b`. Weights are shared across absolute squares (translation invariant), which the
piece-square feature transformer cannot share. A low-rank pair term over absolute features (`sum_k (sum_i u_ik)^2`)
was considered and not built: it is the same function class as extra unclipped FT neurons, and the shipped net
already multiplies FT neuron pairs in its head.

Engine (`src/nnue_pairs.rs`): both views' pair sums kept per NNUE stack slot, updated in `push_move` from the
move's feature delta (unchanged pieces visited once per changed piece); `RADIUS` limits pairs to a Chebyshev
neighbourhood. Test `pair_sums_incremental_match_full` (random table, random games from two FENs; radius 0 and 2).
Off unless `RUSTDUCK_PAIRS=1` (zero table: identical tree, bench unchanged).

## Engine cost (laptop M3, loaded; bench 13, 1,057,859 nodes both ways, /usr/bin/time -l)
- All pairs: instructions **+10.6%** (12.06G -> 13.35G, 4 interleaved pairs, spread < 0.5%), cycles about +10%. Over budget.
- Radius 2 (5x5 neighbourhood): instructions **+3-4%** (11.9-12.1G -> 12.38G, 3 pairs), cycles about +1% (noisy). Borderline.

## Residual probe (`nnue-trainer pairprobe`, CPU, 1 thread)
The shipped net (main a33c9423, kb16m-s4 H1536) is frozen; small models are fitted on its output with the
trainer's loss (lambda 0.5) and scored held out. `c1` = per-bucket scale/bias + a 768 piece-square term (control);
`rel` = c1 + the pair term. A pair term that adds information the net lacks should beat c1 on held-out data.

| train | held out | lr | c1 | rel | rel - c1 |
|---|---|---|---|---|---|
| val-g12 (1M) | val-g13 (710k) | 1e-3 | 0.018334 | 0.018454 | +1.2e-4 (train -3.5e-4: overfits) |
| val-g12 | val-g13 | 2e-4 | 0.018357 | 0.018370 | +1.3e-5 |
| val-g12 | val-g13 | 5e-5 | 0.018387 | 0.018363 | -2.4e-5 (c1 best at lr 1e-3: 0.018334) |
| val-g12 | val-g19 first 300k | 5e-5 | 0.019998 | 0.019997-0.020003 | ~0 |
| val-g12+g13 | val-g19 300k | 1e-3 | 0.020051 (ep 1) | 0.020171; radius 2: 0.020056 | worse |

Net alone on val-g19 300k: 0.020000. For scale: seed noise at 1/10 is about 3e-5, the H1024 -> H1536 width
gain 3e-4. Best held-out rel never beats the best c1. Training on older sets (val.bin, val12; Nov labels) fits
a label-scale shift (a ~0.82) and hurts val-g19 for every model, so those runs were discarded.

## Reading and limits
On top of a full-scale net, a translation-shared pair term explains no held-out residual; what it gains on
training data is game-level noise. This is a probe of the frozen net, not joint training: a 1/10-scale net is
less saturated, so a joint run could still differ, but nothing here makes it worth a GPU slot plus the CUDA
work (a per-sample pair loop with a shared-memory histogram backward, ~8.7k floats, fits in 48 KB).
Not tried: the full absolute 768x768 pair table (295k weights; needs far more probe data than 1M positions).
