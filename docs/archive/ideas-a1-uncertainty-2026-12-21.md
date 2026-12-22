# Ideas program A1 (continue): eval-uncertainty-scaled pruning margins, 21 Dec 2026

Branches: `ideas-a1-continue-base` (code, default off, bench 121535 = main a33c9423),
`ideas-a1-continue-head` (e216c8f8, UncMode=1, bench 115405), `ideas-a1-continue-cheap` (4050113e,
UncMode=2, bench 119420). The `-v1` branches (05ba96af, a56a2e71) search identically but computed u
twice per node; OpenBench test 36 runs head-v1.

## What was built

- `uncdump <in.bin> <out.f32> [limit]` (dev command, `src/search.rs`): per 32-byte training record,
  75 f32: label (stm, net units), the current net's static eval (net units), result, pieces, output
  bucket, SEE en-prise counts (both sides), material, in check, hanging counts from threat maps
  (both sides; computable in search), and the pairwise head's hidden activations sq(z1) [32] and
  sq(z2) [32] (`HeadNet::hidden`, exact SIMD kernels).
- Offline fitters `tools/unc-fit/fit.rs` (gate metrics, WDL target) and `fit2.rs` (engine-cp
  target, RFP simulation, exports the constants in `src/unc.rs`). Build with
  `rustc --edition 2021 -O`. Fit on val-g19's first half (D2102 rows), score on the second half
  (contiguous halves of a file written
  as whole games, so at most the game at the boundary is in both).
- Instead of a new 2H dot product on the accumulator (the 6 Nov design), the "head" is a per-bucket
  linear readout of the main net's own hidden layers (sq(z1), sq(z2); 64 values) plus |eval|,
  |eval|^2: 67 weights per bucket, the main net frozen, no GPU. A 32-unit MLP readout on the same
  inputs was only +0.003 AUC better, so the engine uses the linear one.
- Search (`src/unc.rs`, tunables `UncMode`, `UncRfpK`, `UncFutK`): the RFP margin and the per-move
  futility margin become `margin * clamp((u / median)^(K/1024), 1/2, 2)`, K = 512 (sqrt). u is
  computed lazily, only at nodes where the scaled and unscaled decisions can differ
  (`se - m/2 >= beta > se - 2m` for RFP, and the futility equivalent). Arm 1 = head readout, arm 2 =
  cheap cells (|eval| 8 bins x pieces 4 x hanging-stm 3 x hanging-opp 3; fitted cell means).

## Gate 1 (offline, val-g19, 525,919 held-out positions)

WDL target t = |sigmoid(label/400) - sigmoid(eval/400)|, large = t > 0.0622 (as on 6 Nov).
95% intervals on AUC differences from 20 contiguous game blocks.

| predictor | Spearman t | AUC large | top-10% captures large |
|---|---|---|---|
| cheap cells, spec's 3 features (\|eval\|, en-prise, material gap) | 0.473 | 0.743 | 21.9% |
| cheap cells, 6 features (+ pieces, in check, en-prise split by side) | 0.526 | 0.784 | 24.4% |
| cheap additive control, same 6 features one-hot | 0.484 | 0.761 | 23.1% |
| head readout, linear sq(z2) only | 0.546 | 0.797 | 25.1% |
| head readout, linear sq(z1), sq(z2) (engine) | 0.561 | 0.807 | 25.9% |
| head readout, MLP32 | 0.567 | 0.810 (+0.026 +- 0.002 vs 6-feature cells) | 26.1% |
| head + cheap, MLP32 | 0.581 | 0.818 (+0.033 +- 0.002) | 26.6% |

Engine-cp target (|label - eval| clipped 400 engine cp, in-check rows dropped, in-search features):
cheap cells Spearman 0.481 / AUC(err > 50) 0.752; head readout 0.539 / 0.781; |eval| alone 0.403 / 0.710.
The sign of the error stays hard to predict (Spearman with the downside error 0.14 head, 0.12 cheap).

Verdict on gate 1: **pass as specified, marginal against the strongest control.** Spearman 0.56 >=
0.45. AUC of the engine's linear readout: +0.064 over the spec's 3-feature cells, +0.045 +- 0.003
over an additive model of 6 cheap features, but only +0.022 +- 0.002 over 6-feature cells, under the
0.03 bar. (The A2 agent's additive control reached 0.778 on its own subsample and feature set; +0.029
against that number, not a paired comparison.) Passing depends on which control is used, so the
cheap arm in games is the test that matters. As on 6 Nov, u mostly re-learns the cheap features.

Limits: labels are 5,000-node searches by an older engine/net, and the target uses the raw eval while
search prunes on the corrected, TT-refined eval. The shipped readout is fitted on half of val-g19;
refit it on training data before any merge, so the validation set stays unused by the engine.

RFP simulation (offline proxy, not Elo): wrong-prune mass E[max(0, downside - m*s)] at equal mean
margin, relative to a fixed margin. At m = 120 cp, K = 512: head 0.63 (near-equal |e| < 300: 0.76),
cheap cells 0.74 (0.90), |eval| alone 0.77 (1.45, i.e. worse near equality).

## Cost

u is computed at about 11% of bench nodes. After computing it once per node: head about -5% NPS,
cheap about -3% (means of 4 interleaved laptop rounds, no interval: rounds varied by over 10%, so
indicative only; x86 not measured). The head arm recomputes the pairwise input and L1 from the
accumulator (and forces an accumulator update when the eval came from the TT); the cheap arm pays
four threat-map passes. Bench nodes: head -5.0%, cheap -1.7%.

## Gate 2 (OpenBench fixed-node, 200k nodes, Hash 256, UHO)

All vs main a33c9423; intervals are 95%, from game pairs (pentanomial).

| arm | test | games | Elo |
|---|---|---|---|
| head (05ba96af) | 36 | 3,000 | +0.7 [-5.8, +7.1] |
| cheap cells (4050113e) | 43 | 2,544 of 3,000 (still running, 22 Dec 08:16 UTC) | +1.4 [-5.7, +8.4] |

Head minus cheap: -0.7, 95% about +-10 (unpaired), so gate 2's "head must beat the cheap arm" is not
met. To reach +5 at 3,000 games the cheap arm would need about +25 over its last 456 games (roughly
2.8 standard errors away), so it is treated as missing the bar too.

The head arm misses the bar for a timed test (lower bound > 0, or point >= +5 at >= 3,000 games).
Fixed nodes also hides its ~5% NPS cost. One setting only (K = 512 on both margins): this does not
exclude a small gain or a different setting.

## Verdict (22 Dec)

**Drop both arms; nothing to nominate.** The offline signal is real, but at this setting it gives no
gain that 2,500-3,000 fixed-node games can see. Gains above about +7 to +8 are unlikely; small ones
are not excluded. Offline AUC and the RFP simulation did not predict a game gain.
