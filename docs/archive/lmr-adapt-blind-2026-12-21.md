# Self-adjusting LMR (ideas program, blind agent e1), 21 Dec 2026

Branch `ideas-lmradapt-blind-v1`. Built blind: no earlier branches, harvest entry or plan passages on
adaptive reductions were read (only `scripts/tried.py --no-docs lmr reduction` for closed LMR variants;
the OpenBench queue listing showed the title of the continue agent's test 37, nothing more).

## What was built

- `LmrAdapt` (UCI check, default false) plus `LmrAdaptGain` (512), `LmrAdaptMax` (768),
  `LmrAdaptShift` (14), `LmrAdaptBias` (0). Off: bench-identical to main (121535).
- Signal: every reduced quiet-move search reports whether its reduced score beat alpha (the
  re-search trigger). Each event adds 1 to an observed sum and the expected fail-high rate for its
  node type (PV / cut / all) and depth bucket (<=4, 5-6, 7-9, 10+) to an expected sum; both decay by
  2^-14 per event (window ~16k reduced searches, ~60k nodes). The expected rates are a fixed prior
  table measured on 1,200 self-play positions at depth 13 (0.49% overall; cut nodes 0.5-1.9%,
  all nodes 0.05-0.13%).
- Control: quiet LMR += -Gain/1024 ply * log2(observed/expected), capped at +-Max/1024 ply.
  Pooled over node types (per-bucket counts are too thin: all-node buckets see ~4 fail highs per
  4k searches). Per thread, kept across moves, cleared by ucinewgame. Captures unchanged.
- `--features lmrstats`: per-bucket counters (reduced searches, fail highs, confirmed fail highs)
  plus an optional miss probe (`RUSTDUCK_LMR_PROBE=k`: every k-th reduced fail low is also searched
  at full depth to see if it would have failed high), dumped by the `lmrstat <label>` command.

## Offline evidence (laptop, single thread, fixed depth 13, 30 UHO games x 40 plies)

| quantity | value |
|---|---|
| reduced-search fail-high rate (main) | 0.49-0.54% of reduced quiet searches |
| of those confirmed at full depth | 66-69% |
| miss rate (reduced fail low, full depth fails high), probe 1/4 | 0.22-0.24% |
| corr(this move fh, this move miss), per move | 0.62 |
| corr(previous move fh, this move miss), node-type/depth-mix adjusted | 0.22 (K=1), 0.28 (K=4 moves) |
| miss ratio, bottom vs top quartile of previous fh ratio | 0.79 vs 1.05 |

So the signal is real and persists across moves, but its spread is modest (+-15% around the mean
miss rate). With LmrAdapt on (probe build, same positions) the overall miss rate did not change
(0.24% both ways); the shifts by state (-4% relative when reducing less, +3% when reducing more)
have no interval and may be noise. The prior table and these rates come from probe runs, whose
extra searches also fill the TT, so they are approximate. Depths above 13 reuse the 10-13 rates.

Tree size at fixed depth, games replayed from a depth-11 game record (so no variant played them at
depth 13; the record itself came from the off engine at depth 11):

| variant | nodes vs off (geo mean, 95% CI clustered by game) | re-search % | iteration growth 12->13 |
|---|---|---|---|
| off (main) | 1 | 0.540 | 2.19 |
| control: bias +1/1024 ply | 1.006 [0.971, 1.043] | 0.539 | 2.21 |
| LmrAdapt on (defaults) | 1.001 [0.955, 1.049] | 0.523 | 2.22 |

adj while on: mean -50/1024 ply, p10 -242, p50 -58, p90 +161.

**Measurement trap found:** replaying games whose moves the "off" engine chose itself made every
variant, even a 1/1024-ply bias, look 14-19% bigger at fixed depth (CI excluding 1), because only the
original engine's TT and history predicted the replayed line (likely cause, not proven: the
effect vanished, 1.006, once the replayed games came from a different depth). Replays for node comparisons must use a
game record that none of the compared variants produced. The 13-position bench is similarly chaotic
(bias -8 gave +14% nodes, -1 and +8 nothing).

## OpenBench

Test 35: `LmrAdapt=true` vs off, both 9531bd56 (off = main's search), N=200000, Hash 256, 1 thread,
UHO book. After 1,344 of 3,000 games: +286 -315 =743, pentanomial [9, 169, 341, 148, 5],
**-7.5 Elo [-17.3, +2.3]**. Unfinished: it was lowered to priority -2 on 22 Dec 02:52 UTC and has had no
games since. No timed test was run; the gate for one was not met.

## Verdict

Drop these settings. Evidence strength: one unfinished fixed-node screen leaning negative, so not a
refutation of adaptive reductions in general. Reaching the +5 gate at 3,000 games would need about +15
over the remaining 1,656. Gain, window, cap and per-node-type control were not tested.
