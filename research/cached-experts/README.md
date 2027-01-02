# Reusing neural work across branches · 2 January

**Try two small cached networks conditioning the current NNUE.** One sees all pawns, one sees all knights and bishops, each in fixed board coordinates. The same subset anywhere in the tree gets the same vector. No root approximation, invalidation walk or dependence on the path. The ordinary NNUE still sees the full current position.

## What fits

On 863,580 evaluation-cache misses, the pawn network missed 8.28% of the time and the minor network 9.45%. Together that is **one new vector per 5.64 evaluations** instead of two per evaluation. Combining both inputs in a single network raised misses to 35.32%. The stable tag replay checked actual bitboards on hits across 48 epoch schedules (check.rs). Use a valid bit and handle hash collisions before deployment. Each active direct-mapped table uses 144 KiB at 2,048 entries and 16 floats plus a 64-bit tag per entry.

These are **extra wall times in search** with untrained FP32 weights. Each miss sums piece-square vectors then applies two clipped dense layers. Four layers repeat the matrices for timing. Each evaluation includes cache work and a paired-product readout consumed by black_box. The proposed NNUE integration below has yet to be timed.

| Mode in raw file | rounds-stable, width 16 | Extra | rounds16 / rounds32, king orientation bits in keys | Extra 16 / 32 |
|---|---|---:|---|---:|
| 1 | Separate pawns and minors | 2.07% | Separate pawns, minors, remaining pieces | 5.11% / 11.46% |
| 2 | Separate, four layers | 3.29% | As above, remaining pieces summed directly | 5.31% / 9.83% |
| 3 | Joint pawns and minors | 3.37% | Three overlapping pairs of groups | 13.27% / 30.33% |
| 4 | Joint, four layers | 4.94% | Three separate, uncached | 16.23% / 40.83% |

Rustduck 8c8e957d, Apple Silicon, one thread, 16 MiB hash, fresh searches on 64 roots at 25k nodes. Six modes rotated and reversed, first round discarded. Median excess over the mean of two same-round no-work controls. See cost.txt for ranges and control 5 versus 0. The cheapest arm ranged from −1.79% to +5.63%, controls from −0.54% to +3.79%. Treat small differences cautiously. All 144 passes matched the trace's printed search output after removing elapsed times, plus within-build move and call-count assertions. At an assumed 76 Elo per doubling, 2.07% costs roughly 2.25 Elo. Remeasure on match hardware. No strength result here.

## What could be lost

A separate test replayed the historical trained all-pairs (AP) head on the root compiler corpus. It asks how much of the full head's **sibling score differences** survives restricting interactions. These are different models from the timing probes. We verified full and ablated outputs against the archive, reused the last 40 roots excluding positions from the first 24 and each root's initial sample, and compared 240,998 pairs in 460 sibling sets. The metric is one minus squared error relative to ablating AP, with the full model as target. See signal.txt for RMSE, percent recovered, 95% whole-root bootstrap intervals and top-choice matches. This is exploratory reuse of the same corpus.

* Keeping both endpoints current and restricting blockers to two groups recovered 85.1% [81.0, 89.1], 434/460 choices. Same-group nonpawns use that group plus pawns. Frozen root blockers scored 80.1%, pawn blockers alone 81.6%.
* With separate groups, within-group interactions see only their own blockers. Cross-group terms use current × root plus root × current minus root × root with root blockers. This recovered only **22.6%**. Restoring direct pawn–minor interactions with their own blockers got to 35.4%. The cheap decomposition loses important interactions. The 85% figure cannot be assigned to the 2% architecture.

## Next discriminating test

Freeze current NNUE. Learn small residual shifts to the first 15 hidden preactivations before clipping and squaring, leaving the linear skip untouched. This lets the same pawn or minor vector change its effect when a rook moves. Account for side to move and reflections at readout. Compare separate vectors, a joint pawn–minor vector, and a matched ordinary head without cached inputs. Include an additive scalar control to isolate the benefit of conditioning. First fit on disjoint openings with deeper scores and compare sibling errors on fresh roots, bootstrap by opening. Stop if the conditioned arm cannot beat both controls. If it does, verify quantized parity, time the real integration and require fixed-node gains to cover measured cost before a timed gate. No paid run justified yet.

## Reproduce from branch root

Use the original joined ap32h-s2 checkpoint and tactical-rank-1229 judge. Run the first command and set archive to the printed replay directory. Use a fresh scratch directory at tmp/parts.

```sh
bash scripts/diag/root_compile/ceiling_run.sh "$net" "$judge"
r=research/cached-experts
mkdir -p tmp/parts
cp "$archive/roots.txt" tmp/parts/
bash "$r/trace.sh"
bash "$r/replay.sh" "$net" "$archive/ceiling.tsv"
python3 "$r/signal.py" "$archive/ceiling.tsv"
rustc -O --edition 2021 "$r/check.rs" -o tmp/parts/check
tmp/parts/check
rustc -O --edition 2021 -C target-cpu=native "$r/timing.rs" -o tmp/parts/time
tmp/parts/time
bash "$r/live.sh"
bash "$r/stable.sh"
python3 "$r/report.py" tmp/parts/rounds*
```

time.txt is the 32-wide standalone replay. Modes 0–2 are separate groups uncached, cached at 256 and cached at 2048. Modes 3–5 repeat for overlapping groups. Use the in-search measurements for budgeting.
