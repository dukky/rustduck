# Move and clock history for learned time management, 21 December

The extraction records all available previous moves from the supplied
opening onward. Each move records the UCI move, moving piece, side, elapsed
time, pre-move clock, capture and check. Book moves have a missing-time marker.
The current move and all future moves are excluded. Earlier board history
can be unavailable when a game starts from an EPD.

## Candidate sizes

| Input set | Inputs | Hidden units tested | Information |
|---|---:|---|---|
| Current | 14 | Linear, 8, 24 | Current search state, own clock and opponent clock |
| Summary | 30 | Linear, 8, 24 | Current inputs plus per-side recent and whole-game time-spend summaries, volatility, captures and checks |
| Sequence | 110 | 8, 24, 48 | Summary inputs plus the ordered last eight half-moves, with timings, moving piece, displacement and tactical flags |

The 8-unit current model has 129 learned weights and biases. The 24-unit
summary model has 769, and the 48-unit sequence model has 5,377. A
full-sequence encoder could consume every move, but these experiments first
test whether coarse history and recent move order add predictive information.

Training and calibration used the laptop CPU and 637 and 161 positions,
respectively, from the 120+1 ladder. Independent test cohorts were 599
Rustduck–Clover 10+0.1 positions and 96 deliberately clock-skewed or equal
MacBook positions. There were no overlapping opening positions. Node-spend
matching on the test inputs selects only a budget scale. It keeps the
trained weights fixed and uses no test labels.

## First comparison

| Policy | Clover move loss | Early laptop move loss |
|---|---:|---:|
| Shipped clock rule | 0.007560 | 0.006987 |
| Current 14 inputs, 8 hidden | 0.007065 | 0.006292 |
| Current 14 inputs, 24 hidden | 0.007059 | 0.006292 |
| Summary 30 inputs, 24 hidden | 0.007019 | 0.006292 |
| Sequence 110 inputs, 24 hidden | 0.007045 | 0.006316 |
| Sequence 110 inputs, 48 hidden | 0.007178 | 0.006292 |

The best summary point estimate on Clover was 7.2% lower than the clock
rule and about 0.6% lower than the current-input net. Fully ordered inputs
increased held-out prediction error and did not improve the best match-cost
decision result. In the early laptop test, the plain time manager without
the opponent-clock term also scored 0.006292, and the clock rule's higher
loss came from two turns.

A second screen represented both clocks as fractions of their initial
timed clocks. Some fits trained only on iterations within 0.5–1.5x the
baseline soft stop. Normalizing the clocks reduced the 14-input 24-unit
net's early laptop prediction RMSE to 0.016140, compared with 0.026964 for
the existing 8-unit model. It left the decisions at the same move loss.
The best normalized Clover fit, the 30-input 24-unit model trained near the
stop threshold, scored 0.007020 versus 0.007560 for the clock rule. Its
paired opening-bootstrap interval for the absolute delta was
−0.002079 to +0.000367.

## Later-clock holdout and reproducibility

The later laptop sample used pairs of half-moves starting at 24, 40, 56
and 72. A block was retained only if both colors in both arms reached
those two half-moves. This produced 328 reference traces on the same 12
opening clusters, with 96, 96, 88 and 48 turns from those four blocks.
The median projected soft shift was 5.24%. This sampling uses the game
length and fixed plies, before looking at the loss labels.

At approximately matched spend (1.008 vs 1.013 nominal budgets), the
near-stop 30-input, 24-unit fit scored 0.005440 against the basic rule's
0.005897, a 7.7% reduction. The paired interval on the absolute delta
was −0.001014 to −0.000021. That conditional result appeared across two
changed-loss positions versus the plain stop rule and was selected
after the model grid. It needs prospective replication.

Across training seeds 7, 19 and 31, the same model's loss reductions
against the clock rule were **7.7%, 3.5%, 1.7%** on the later laptop
sample and **7.1%, −4.1%, 3.0%** on Clover. With seed 7 and the scalar
budget calibrated on half the target openings and checked on the other
half in both directions, the reductions were **1.7%** on the laptop and
**7.0%** on Clover. Both group-bootstrap intervals crossed zero.
Ladder-only calibration also missed the target spend in both domains.
This leaves the compact history model as a lead, with no verified
improvement at the planned 10% screen or in timed play.

## Disposition

The later 200k-node replay controlled the comparison against the shipped
25% rule on 1,798 held-out turns. It found no repeatable learned gain and
closed this offline approach. OpenBench test 24 was stopped at zero games.
Its clock-gap data would have changed the inputs while leaving the
fixed-node move-quality objective unchanged. Game-result tuning of the
existing rule continues on OpenBench tune 26.
[Closing experiment and replacement](https://github.com/dukky/rustduck/blob/tm-resume-1221/docs/archive/tm-learned-close-2026-12-21.md)

`restore_openbench_clocks.py` handles asymmetric verbose PGNs if needed
for future data. With the two nominal clock times supplied, it restores
initial clock tags from the engine roles and the runner's ScaleFactor.

Reproduce the history fit using `tmextract --history` to export pre-move
metadata and `clock_history.py` to attach it to reference traces. Pass
`--history-grid` or `--normalized-grid` and `--target loss` to
`fit_clock.py`. Add `--match-test-spend` for the budget-matched sensitivity
checks.
