# NNUE forward-pass confidence signal (ideas program, blind agent a2, 21 Dec 2026)

Question: without retraining, does anything inside the net's own forward pass say when its static eval is
likely to be wrong, better than obvious board features? If so, prune/reduce less where it is unreliable.

## Offline study

Tool: `nnprobe <records.bin> <out.tsv> <stride> <offset> <nodes> <threads>` (src/nnprobe.rs, on the
branches below). For each sampled 32-byte record it writes the shipped net's forward-pass diagnostics
(linear vs head output, neighbouring output buckets, accumulator clipping, L1/L2 dead/linear/saturated
counts, L3 positive/negative mass, an L2 sensitivity term), cheap board features, and a fresh fixed-node
search score from a cleared engine.

Data: `val-g19.bin` (held out, never trained on). Two targets:
- A: |eval - search| with a fresh 20,000-node search by the same main build (20,954 positions, every 50th
  record; ~depth 9).
- B: |eval - stored label| (5,000-node datagen score from main 6c9db3d; 210,350 positions, every 5th record,
  regression on a 1-in-5 subsample).

Cheap baseline (10 features): |eval|, piece count, material and non-pawn imbalance, non-pawn total,
hanging pieces per side (attacked and undefended or attacked by a cheaper piece) and their largest
value, legal-move count. `|NNUE - 2 x HCE|` was tried as an extra baseline and adds nothing.

Method: OLS (ridge 1e-3, raw + log terms) on log1p|err| (|err| capped at 1000 cp), 2-fold by file halves
(whole-game blocks), held-out R2, Spearman, AUC for |err| > 100 / > 200 cp.

| Feature set (target A) | R2 | rho | AUC>200 |
|---|---|---|---|
| cheap baseline | 0.153 | 0.394 | 0.713 |
| abs eval only | 0.134 | 0.370 | 0.695 |
| abs eval + L2 sensitivity | 0.173 | 0.407 | 0.719 |
| cheap + L2 sensitivity | 0.186 | 0.429 | 0.736 |
| cheap + all activation stats | 0.208 | 0.460 | 0.760 |
| cheap + all NN signals | 0.215 | 0.469 | 0.768 |

Both folds agree (cheap 0.160/0.146 vs cheap+NN 0.224/0.206). Target B on 42k positions: cheap 0.162 ->
cheap+NN 0.222, AUC>200 0.748 -> 0.789. Inside |eval| < 300 cp (target A): cheap 0.144 -> 0.207,
AUC>200 0.706 -> 0.786. Evidence: moderate (two targets, two folds, consistent), offline only.

The single best signal is the L2 sensitivity `S = sum_m |w3[m]| * clamp(z2[m], 0, 1)` over L2 neurons
below saturation: how steeply the output depends on unsaturated last-hidden-layer neurons. Bucket
disagreement (evaluating with the neighbouring output bucket) is weaker (alone +0.01 R2) and costs two
extra head passes, so it was not used. S grows with |eval| (median 0.59 at |eval| < 50 cp, 2.5 at
800-1500), so search uses `rel = S / (0.45 + 0.65 ln(1 + |eval_cp| / 100))` (median fit), with classes at
its 20th / 80th percentiles (0.63 / 1.44).

Mean |err| (target A, net cp) by class, and the obvious-feature rule (high = something hangs, low =
nothing hangs and |eval| < 80 cp) for comparison (frac / mean |err| / share > 150 cp):

| | low | normal | high |
|---|---|---|---|
| all, rel | 0.20 / 87 / 0.17 | 0.60 / 144 / 0.31 | 0.20 / 159 / 0.37 |
| all, cheap rule | 0.16 / 55 / 0.07 | 0.54 / 139 / 0.31 | 0.30 / 172 / 0.39 |
| abs eval < 100, rel | 0.29 / 36 / 0.02 | 0.43 / 64 / 0.08 | 0.28 / 107 / 0.21 |
| abs eval < 100, cheap rule | 0.63 / 55 / 0.07 | 0.12 / 69 / 0.10 | 0.25 / 99 / 0.17 |

So the net signal is mostly orthogonal to the cheap features (it separates errors within hanging /
not-hanging strata) and is strongest near equality, where pruning decisions bite; over all positions the
cheap rule's |eval| term makes it the better 3-way classifier. Target B (210k positions) reproduces every
row within a few cp.

## Search wiring

- Head kernels (scalar, NEON, AVX2 / AVX-512 path) also compute S (a masked multiply-add over 32 floats
  and a horizontal sum) into a thread-local; a unit test checks SIMD vs scalar S.
- The eval cache stores the class in two spare tag bits (58-59); a node whose eval came from the TT reads
  the class from the eval cache (normal class on a miss).
- Razor, RFP and quiet-move futility margins are scaled by `SensLowPct` / `SensHighPct` (tunables).
  Both 100 = off and bench-identical to main (121535).
- Class shares in bench search: low 22%, normal 63%, high 15%.

Branches:
- `ideas-nnconf-blind-probe` d56ac814: infrastructure + nnprobe, off (bench 121535).
- `ideas-nnconf-blind-sens` ca023d34: low 80%, high 125% (bench 108060).
- `ideas-nnconf-blind-cheap` 67cf24dd: control arm, same margins from the cheap rule
  (hanging pieces + |eval|) instead of the net (bench 127810).

## Games

OpenBench test 39: `ideas-nnconf-blind-sens` ca023d34 vs main a33c9423, 200,000 nodes per move, Hash 256,
UHO book, 3,000 games: **+0.1 Elo [-6.5, +6.7]** (95%, pentanomial 12 / 370 / 736 / 369 / 13).

This misses the program's bar for a timed test (lower bound > 0, or point >= +5 at >= 3,000 games), so no
timed test was run. The cheap-rule control arm was built but not played: with no gain to attribute, it
could not change the decision. NPS cost was not measured.

## Verdict

Not nominated. The signal predicts eval error offline, but this use of it (three margins, 80% / 125%)
shows no gain. One screen with a +/-6.6 interval is inconclusive about a small gain, not proof of none.

Limits of the offline result:
- It measured the raw net eval. Search prunes on the eval after correction history and the TT bound, which
  may already remove part of the predictable error. Not tested; it is the first thing to check.
- Records are quiet game positions, not search-tree nodes.
- The |eval| normalisation and class thresholds were fitted on the same positions the class table reports
  (target A); target B shares the validation file, so it is not an independent sample.
- The regression baseline is linear in 10 features; a stronger cheap model could close part of the gap.
- Not tried: using the signal in LMR, null move or qsearch, and other margin percentages.
