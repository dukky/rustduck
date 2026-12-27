# Threat nets, 27 December 2026

**For review before choosing a full-scale run.** Can 256 relation columns save
enough time to beat 512 on the clock? The smaller net retains 82% of the
validation improvement after three of four epochs. The missing measurements
are its inference cost and playing strength. Keep 512 as the benchmark.

## What the games establish

| Inputs | Fixed nodes, Elo | 10+0.1, Elo | 60+0.6, Elo |
|---|---:|---:|---:|
| Earlier under-attack flags | +7.3 ± 3.7 | +0.1 ± 3.1 | — |
| `wide` | +23.8 [+17.8, +29.9] | +10.3 [+4.6, +16.1] | +9.2 [+1.7, +16.8] |
| `rel512` | +79.9 [+73.8, +86.1] | +25.5 [+19.7, +31.3] | — |

The earlier flags had a different control and 200k nodes per move. The new
experiments use 100k nodes and the same one-tenth-scale control, `a-s1`.
OpenBench 175, 177 and 178 cover `wide`, 179 and 180 cover `rel512`.
The timed results use the optimised engines. The first implementation of
`wide` scored −48.0 at 10+0.1 (176), which shows how much implementation
cost can change the verdict.

The relation inputs describe which piece attacks or defends which other
piece, including both squares. The large gain at equal nodes survives in
timed play even though the fast implementation (`0841fc5f`) took 1.48×
the control's time per node on AVX-512 and 1.64× on AVX2 on one server.
Other machines measured 1.50–1.77×. The difference between fixed-node and
timed Elo cannot be attributed entirely to speed from these matches alone.

## Matched training checkpoints

Both runs keep H1536 and the full relation set. Only the number of columns
updated by relation rows changes. They share the control's data order,
initialisation and seed. See the [experiment design](https://github.com/dukky/rustduck/blob/3f6abc66/docs/net-inputs-1226.md).
These are epoch-end val-g13 losses from the training log through 20:15 UTC,
before final export checks.

| Epoch | Control | rel512 | rel256 | Reduction vs control, 512 / 256 | Reduction retained |
|---|---:|---:|---:|---:|---:|
| 1 of 4 | 0.019247 | 0.018660 | 0.018735 | 3.05% / 2.66% | 87.2% |
| 2 of 4 | 0.018900 | 0.018360 | 0.018445 | 2.86% / 2.41% | 84.3% |
| 3 of 4 | 0.018683 | 0.018119 | 0.018219 | 3.02% / 2.48% | 82.3% |

Retention is (control − rel256) / (control − rel512). The absolute gap
between widths grew from 0.000075 to 0.000100. One seed and three
checkpoints give little basis for extrapolating to full training.

## How fast would 256 need to be?

Using the experiment's rough 76 Elo per doubling of speed, a time-per-node
ratio of r against the control costs about 76 × log₂(r) Elo. The middle
column adds that cost to the measured +25.5 for 512 at 10+0.1.

| rel256 time per node vs control | Fixed-node Elo needed to match +25.5 | Timed Elo if fixed-node gain is +67 |
|---|---:|---:|
| 1.50× | +70.0 | +23 |
| 1.40× | +62.4 | +30 |
| 1.35× | +58.4 | +34 |
| 1.30× | +54.3 | +38 |
| 1.25× | +50.0 | +43 |

The +67 scenario assumes the halfway loss retention carries over to Elo
(84% of +79.9). It breaks even near 1.46×. Applying the same assumption at
epoch three gives about +66 and 1.45×. There is no established conversion
from validation loss to Elo. Use the middle column with measured results
to plan games, and let timed games decide.

## Suggested checks for the next agent

1. Compare the exported nets on val-g13, val-g19 and held-out T80 March.
   Verify engine evaluations against the trainer before playing games.
2. Measure 256 and 512 against the same control on AVX2 and AVX-512.
   Interleave runs on quiet cores and report spread. For each width check
   the optimised implementation against its own reference. Test eight-bit
   weights separately so the width comparison stays interpretable.
3. Play 256 against `a-s1` at 100k nodes, then directly against 512 at
   10+0.1 and 60+0.6 with paired openings and matched hardware. If close,
   check a second seed before committing full-scale GPU time.
4. Consider 128 only if the 256 measurements show enough further savings
   are possible. Finding changed relations has a cost at every width.
   The small H256 pilot is a reason to investigate, with limited evidence
   for how H1536 will behave.

A sustained +30 to +40 would cover 20–27% of the roadmap's estimated
150 self-play Elo gap to the March target. That is a scale comparison.
The one-tenth-scale results do not establish a gain over current main.
A rented full-scale run needs owner approval, and the resulting net still
needs the [GitHub net and long-time-control gates](development.md).
