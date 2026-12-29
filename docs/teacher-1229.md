# Does a better teacher make a better student? Stage 1: stopped at the gate (29 Dec 2026)

Question, arms and bars: `docs/transformer-plan-2026-12-29.md` (branch `transformer-plan-1229`), section 5. Method and positions: `docs/rescore-1226.md`
(branch `rescore-net-1226`): judge B = release 1.0 at 1M nodes, scales fitted on one half and read on the other, 95% intervals.

**Gate, fixed before: the threat net's error on own positions at least 8% below the old teacher's. Measured: 2.1% below. Not met, so nothing was scored or trained.**

| error (rmse) against judge B | old teacher | threat net | change |
|---|---|---|---|
| own, net alone (n = 7,936) | 0.0739 | 0.0723 | -2.1% [-4.0, -0.3] |
| own, blended with the stored label, weight 0.4 | 0.0592 | 0.0587 | -0.9% [-1.7, -0.1] |
| Lc0, net alone (n = 3,968) | 0.0745 | 0.0721 | -3.2% [-6.1, -0.5] |
| Lc0, blended, weight 0.15 | 0.0369 | 0.0370 | +0.1% [-0.4, +0.7] |

Stored labels alone: own 0.0635, Lc0 0.0386. Fitted scales in the blend: threat net 0.59 own, 0.55 or 0.56 Lc0; old teacher 0.59 and 0.57.

**Cross-check without judge B, looked at afterwards, not part of the gate.** Against the stored scores (55,351 own, 27,968 Lc0 positions) the threat net's error is 2.4% [1.7, 3.1] and 3.2% [2.1, 4.3] lower; against results its log loss
is 0.4% and 0.3% lower. So the net is a little better everywhere, and the small gain is not a quirk of judge B.

**What this says:** this pair of teachers cannot answer the question, because the labels hardly change. It does not say that a much better teacher would not help.

**The scoring engine is exact.** Its fast way (accumulator from the finny table, relation sums from the last position scored) equals the engine's normal evaluation from a FEN with a new state on all 183,415 records tried.
Against the trainer's own evaluation of the same net: equal loss (0.021395) and mean size (409.0) on those records, and at most 0.50 apart on each of 83,415 positions, which is rounding.
The old scoring engine gives the earlier study's numbers again with the new fitting program (0.0739, 0.0745, 0.0635, 0.0386).
The trainer needs `--head pairwise-skip` for this net; without it `eval` and `fen-eval` run and give wrong numbers silently.

Scripts: `scripts/diag/teacher_scorer.patch` (on main 5776a574; study only, not for merging), `scripts/diag/teacher_gate.rs`.
