# Adaptive LMR (ideas program E1), 21 Dec 2026

Idea (19 Dec literature list, forum idea; harvest entry E1): instead of fixed LMR constants, regulate an
overall reduction offset from the observed rate at which reduced searches fail high.

## Build (branch `ideas-e1-continue-adaptlmr`, off by default, bench 121535 unchanged)

- Per search (per thread, per `go`) an index: running average over the last ~2^AdaptLmrShift reduced quiets of
  `failed_high ? 1 / main_rate(depth bucket) : 0`, so it averages 1.0 where main's rates hold. Expected rates per
  bucket (depth 3-4, 5-6, 7-9, 10-13, 14+) are our own measurement below: 0.73, 0.40, 0.28, 0.20, 0.14 %.
- Quiet LMR gets `(target - index) * AdaptLmrGain / 1024` in 1/1024 ply, capped at +-AdaptLmrMax1024.
  Tunables: AdaptLmrGain (0 = off), AdaptLmrTargetPct (100), AdaptLmrShift (12), AdaptLmrMax1024 (768).
- Tune build only: `LmrStatPrint` (per-bucket reduced quiets, fail highs, confirmed fail highs, summed reduction,
  mean applied offset) and `LmrVerifyEvery N` (every Nth reduced fail-low is re-searched at full depth to count
  missed fail highs: the true over-reduction signal, normally unobservable).
- First version had a bug: `>> shift` decay on a coarse index floored to -1 per event, biasing the index to 0 and
  saturating the offset at +max (+0.75 ply everywhere; that run showed -24% nodes to depth 12 and is void). Fixed
  with 1/2^20 index units (fc4d9c3e).

## Measurements (laptop, tune build, 1 thread, Hash 64, 96 UHO openings, `go nodes 300000`, fresh game each)

Main (gain 0):

| depth bucket | reduced quiets | fail high | confirmed by re-search | mean R |
|---|---:|---:|---:|---:|
| 3-4 | 4.22M | 0.73% | 67% | 1.41 |
| 5-6 | 2.14M | 0.41% | 63% | 3.10 |
| 7-9 | 1.59M | 0.29% | 63% | 3.95 |
| 10-13 | 0.43M | 0.20% | 64% | 4.30 |

- Per-position spread of the fail-high rate is small: bucket 3-4 p10 0.53% / median 0.75% / p90 0.95%.
- Missed fail highs (LmrVerifyEvery 16, ~496k verified fail-lows): 0.24% of reduced fail-lows would fail high at
  full depth (0.27% at depth 3-4 down to 0.14% at 10-13); per position p10 0.13 / median 0.23 / p90 0.36%.
- The observable signal tracks the hidden one: Spearman(per-position fail-high rate, per-position miss rate) =
  **+0.60** over 96 positions. So the premise holds, but the signal is thin: at 0.5% events a 4096-event window
  holds ~20-30 fail highs (noise ~20% of the index).
- The rate responds to the reduction itself: LmrTableBase 448 -> 0 (about -0.4 ply) lowers the depth 3-4 rate
  0.73 -> 0.59%, -> 948 raises it to 0.85% (loop gain ~0.45 index per ply: stable at the gains below).

Controller on, vs main (same binary, same positions):

| arm | nodes to d12 (geo ratio) | EBF d8->d12 | mean offset | per-position offset p10 / p90 (1/1024 ply) | miss rate |
|---|---:|---:|---:|---|---:|
| main | 1 | 1.716 | 0 | - | 0.237% |
| gain 1024, shift 12 | 1.038 | 1.729 | -38 | -339 / +262 | 0.227% |
| gain 2048, shift 12 | 0.966 | 1.690 | -35 | -443 / +387 | - |
| gain 1024, shift 14 | 0.991 | 1.713 | -16 | -302 / +253 | - |

Tree size is essentially unchanged (EBF within +-1.5%); the controller moves reductions per position by about
+-0.3 ply and cuts the miss rate ~4% (1 SE; weak). It does not shrink the tree; any gain would come from
spending reductions where they miss less.

## Games

OpenBench test 37: `ideas-e1-continue-g1024` f8f5d493 (gain 1024, shift 12, cap 768; bench 120629) vs main
a33c9423, N=200000, Hash 256, 1 thread, UHO: **+2.3 [-3.8, +8.3], 3,232 games**, ptnml [6, 372, 842, 387, 9].
Ended before its 6,000-game cap (marked finished in the database without a log event; not by this agent).

Verdict: inconclusive. It misses the bar set in advance for a timed test (at >= 3,000 games, lower bound > 0 or
point >= +5), so it is not a CI candidate. Untested in games: gain 2048, shift 14, any timed control.
