# Controlled clock-gap dataset, 21 December

Twelve fresh UHO openings were selected with seed 2124 after excluding the
opening positions used in the ladder and Clover trace datasets. Each opening
was played twice with the colors swapped at 6 seconds vs 6 seconds and twice
at 8 seconds vs 4 seconds. Both arms used no increment, the same Rustduck
search and evaluation as `fb62d10c`, and the telemetry build on one thread with
Hash 64. The laptop ran at most two games concurrently with fastchess
`v1.8.2-alpha`. Both arms used the same engine binary.

Every retained turn joins the exact UCI `go` clocks and completed-iteration
telemetry with the current FEN and opening replayed from the game PGN. The
extractor checks that both clocks agree with their reconstructed PGN values.
The game key identifies the arm, opening, and color of the first engine.
Keep entire openings together across both arms and colors when splitting data.

| Arm | Games | Retained turns | Completed iterations | Median soft shift at 25% |
|---|---:|---:|---:|---:|
| 6 s vs 6 s | 24 | 2,817 | 40,184 | 2.51% |
| 8 s vs 4 s | 24 | 2,891 | 39,908 | 9.38% |

The 5,708 retained turns had zero PGN clock disagreements. Six final or
unmatched engine searches in the asymmetric arm were excluded. There were
four time forfeits and zero crashes across the two arms. This short-clock
sample measures coverage and supplies a controlled holdout. It has 12
independent openings.

The archive contains the combined exact-clock JSONL, both PGNs and raw UCI logs, the opening EPD, and a manifest. A separate
reference set uses plies 12 and 13 from each game, one turn per side, to
keep the same sampling scheme for all four games of an opening. Those 96
turns were replayed at a 48k nominal node budget with deeper restricted-root
reference searches. The reference traces are separate from the live
iteration logs.

For each arm, run `tmextract --all <positions.tsv> <games.pgn>` with the
`tmlog` build, then run `scripts/tm_research/extract_clock_log.py` with the
UCI log, extracted TSV, output JSONL and `--arm` name. The collector in
`scripts/tm_research/collect_clock.py` produces the reference traces from
the archived sample TSV.

OpenBench test **24** is queued with 120 color-reversed opening pairs at
60 seconds versus 30 seconds and no increment. Both sides are pinned to
`fb62d10c`. The workers retain verbose PGNs. Use the nominal arm times,
engine roles and worker scale to reconstruct the pre-move clocks when the
uploads arrive. This longer-clock sample is the planned transfer check.

The CCRL Live example exposes per-move engine scores, depths and timing
annotations. Its current-game PGN sample does not include a time-control
tag. Completed archive PGNs could add an external validation cohort once
their time controls and annotation semantics are verified.
[CCRL game export](https://ccrl.live/16064/pgn) · [CCRL archive](https://ccrl.live/pgns/)

## Laptop holdout

Stopping-loss models were fit and calibrated on the corrected 120+1 ladder
traces. The laptop corpus was held out in full, with no overlapping openings.
This compares the basic rule, linear models, and eight-unit nets, with and
without the opponent clock. There were 48 reference-labelled turns per arm.

At matched mean node spend, all policies tied the current rule's move loss,
0.010704 in the equal arm and 0.001881 in the asymmetric arm. Using the
unadjusted ladder calibration, the nets spent more nodes in both arms and
did not improve loss. The labelled asymmetric turns had a median projected
clock-rule shift of 8.75%. A sweep of ±20% around the current soft budget
found a lower-loss stopping point on only one of the 48 asymmetric turns,
versus five of 48 equal-clock turns. The test verifies exposure to large
clock gaps, with few opportunities to learn a better stopping decision.

Self-play with assigned clock odds supplies controlled inputs and search
traces. The deeper replay supplies labels for move quality. A live game
comparison with the learned policy enabled is needed to estimate the effect
on game score. For test 24, hold out whole opening pairs before fitting and
report how many turns actually change loss when the budget changes. A later
peer match can check whether the learned allocation transfers to another
engine's clock behavior.
