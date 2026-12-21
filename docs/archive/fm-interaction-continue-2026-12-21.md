# C2: low-rank piece-pair (FM) interaction term, continue agent (21 Dec 2026)

Idea C2 of the ideas program: add `y_FM = sum_h sum_k w[b][h][k] * s_h[k] * t_h[k]` (s, t = sums of rank-r
factor rows over the active features of perspective h) to the NNUE output. Prior work: prototype branch
`research/fm-interaction` (19103416, 15 Dec: engine `src/nnue_fm.rs` behind a `fm16` feature + CPU trainer),
never trained. It no longer applies to main (conflicts in all four files after 310 commits).

**Verdict: drop.** A frozen-net residual probe finds no held-out pairwise signal the shipped net misses.

## Why a probe first

The net's SCReLU output is already `sum_j o_j clamp(a_j)^2` with `a_j` linear in the features: a rank-1536
quadratic form per perspective (plus the pairwise head's products). A rank-16 bilinear term is the same
function class as ~32 extra unclipped FT neurons. The only things it adds are no clipping and no
quantisation. If those matter, fitting the term on top of the frozen shipped net should reduce held-out loss.
This is much cheaper than 1-2 days of CUDA kernel work plus a ~2 h GPU arm.

## Method

`nnue-trainer fm-residual` (new, `tools/nnue-trainer/src/fmres.rs`; build with `--features h1-32` for the
shipped net). The shipped net (`net/nnue.bin`, kb16m-s4, H1536, pairwise head, unpacked to i16) is frozen. Its
float output `o` is computed once per position. Only the residual term is fitted (Adam, batch 16384, linear
LR decay, lambda 0.5, MSE on sigmoid like the trainer). Then the held-out loss of `sigmoid(o + y)` is compared
with the frozen loss on the same positions. The SE is over blocks of 1000 consecutive positions (whole-game
data). Arms:
- `lin` is a per-feature bias per half, the first-order control;
- `fm:R` is the C2 term;
- `fmlin:R` is both.

The `:p` suffix indexes by piece-square only (768 features). Without it, the full 64-block kb16m-s4 index is
used (49,152 features, the prototype's king-bucketed form).

Neither data source was in the shipped net's training pool.

## Results (held-out loss delta vs the frozen net; negative = better)

**C. Fit on val-g19, first 751,838 positions; held out: val-g19, last 300,000.** Frozen 0.018340. lr 3e-4,
init 0.01. Values are by epoch.

| arm | ep1 | ep4 |
|---|---|---|
| lin:p | +0.000003 ± 0.000011 | +0.000019 ± 0.000017 |
| lin | +0.000005 ± 0.000012 | +0.000036 ± 0.000018 |
| fm:16:p | −0.000000 ± 0.000000 | −0.000002 ± 0.000005 |
| fmlin:16:p | +0.000002 ± 0.000011 | +0.000022 ± 0.000018 |
| fmlin:4:p | +0.000001 ± 0.000011 | +0.000018 ± 0.000018 |
| fmlin:16 | +0.000003 ± 0.000011 | +0.000037 ± 0.000019 |

**D. Same split as C, but lr 1e-3 and init 0.1 / 0.3, so that the FM really learns.** The fit loss falls a
lot: fm:16 goes from 0.0192 to 0.0140, fm:16:p from 0.0192 to 0.0182. The held-out loss gets worse in every
epoch. Best epoch 1 is −0.000001 ± 0.000007; epoch 6 is +0.00046 to +0.0020.

**E. Fit on L1013, 5,000,000 positions; held out: L1014, first 500,000 (laptop self-play, Nov).** Frozen
0.019140. lr 1e-3.

| arm | init 0.01, ep1 | init 0.01, ep4 | init 0.1, ep1 |
|---|---|---|---|
| lin:p | −0.000029 ± 0.000021 | −0.000032 ± 0.000021 | same |
| lin | +0.000057 ± 0.000029 | +0.000207 | same |
| fm:16:p | −0.000047 ± 0.000027 | +0.000087 | −0.000024 ± 0.000029 |
| fm:16 | +0.000482 | +0.001705 | +0.000470 |
| fmlin:16:p | +0.000005 ± 0.000029 | +0.000242 | +0.000013 |
| fmlin:16 | +0.000568 | +0.002226 | +0.000552 |

Run B is not used. It fitted on a 2M mix of L1013 and val-g19 and every arm got worse, which is consistent
with distribution shift.

## Reading

- No FM arm beats the first-order control on held-out data by more than seed noise (~0.00003). The best
  single number is fm:16:p at epoch 1 in E: 0.000018 better than lin:p, with an SE of about 0.000034 for the
  difference. It is gone by epoch 2.
- The king-bucketed form from the prototype (49k features) has a large capacity and spends it on memorising
  games. The fit loss falls 15-25% while held-out loss rises by 0.0005 to 0.0027.
- An independent check came from the c2-blind agent (`ideas-pairs-blind-rel`). Its frozen-net probe used
  different data (fit val-g12, scored on val-g13 and val-g19), a different pair term and a different control,
  and it also found nothing beyond noise.
- Caveat: a frozen-net probe does not cover joint training. There, the FM could take over work from FT
  neurons. But it is a strict subset of what extra FT width buys, so a jointly trained term is at most the
  value of ~2% more H. By the H1024 to H1536 result (+32 at equal nodes for +50% width), that is about +1-2
  Elo at equal nodes before its speed cost. That is not detectable at 1/10, so no GPU slot was requested.
- Engine cost was **not measured**. The prototype must be ported to main first, and the laptop is barred from
  timing runs. Analytic estimate: about 3 changed features x 2 tables x 16 i32 per perspective per move
  (12 AVX2 adds vs ~290 for the FT update), plus a 256 B state copy per ply and a 64-flop readout. That is
  about 1% of node cost with SIMD, and more with the prototype's scalar loop. The c2-blind agent measured
  +3-4% instructions for its radius-2 pair term and +10.6% with all pairs. Neither number matters given the
  probe result.

## Reproduce

```
python3 unpack.py net/nnue.bin main-plain.bin 64 1536   # RDN8 -> plain i16 (scratch helper, 10 lines)
cargo build --release --features h1-32 --target-dir target-h32   # in tools/nnue-trainer
nnue-trainer fm-residual --net main-plain.bin --val val-g19.bin --val-split 751838 --data-n 751838 \
  --buckets 8 --king-buckets kb16m-s4 --threads 1 --epochs 4 --lr 3e-4 --arm lin:p --arm fm:16:p --arm fmlin:16
```
