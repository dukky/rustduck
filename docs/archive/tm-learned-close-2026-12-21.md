# Learned time management: resumed, measured, closed (21 December, evening)

The owner resumed learned time management after the budget pause. This note
covers the formal check the handoff asked for, a review of the method, and
the replacement plan: tune the time-management rule on game results rather
than on an offline proxy.

## Method review (before the numbers)

1. **The offline objective cannot see the clock.** Each trace replays a
   position at a fixed nominal node budget. The search, and so the label
   ("move loss": reference utility of the best candidate minus that of the
   move held at the stopping point), is the same whatever the clocks were.
   Clock inputs can only help offline through accidental correlation with
   position type. The value of time, which depends on the clock (a node
   spent while ahead on the clock is cheaper), is the mechanism behind the
   25% opponent-clock rule's +5.5 STC. The matched-spend metric prices
   every node the same, so it cannot measure that value. On every set below the 25% rule
   is within noise of the current rule offline, even though it won +5.5 Elo [+1.5, +9.5] in
   games. Resume criterion (1), a timed set with large clock gaps, cannot fix
   this. A clock-gap set changes the inputs, not what the objective measures.
   OpenBench test 24, the clock-gap PGNs for this criterion, was stopped at
   zero games for this reason.
2. **Power.** A policy differs from the current rule only on turns where a
   different stopping depth changes the held move *and* the references
   disagree. Within a 0.8–1.25x budget sweep this holds for about 9% of
   turns at 200k nodes (86 of 999). It holds for 8% at 48k (50 of 599 on Clover). Each policy
   actually changed 2–22 held-out turns. The ladder self-holdout's "−19%"
   (tiny net, 161 test turns) came from **2** changed turns.
3. **Hindsight headroom is mostly label noise.** A hindsight stop reaches
   about a tenth of the current loss at about 40% of the spend. However, it picks
   the iteration whose move happens to match the reference, so this bound is
   not reachable from root features. The 11 Dec study reported the same
   0.28T oracle.
4. **Leakage checks.** Splits are by opening (after the last book move),
   including colour reversals. Train and test openings are disjoint. Budget scale
   is matched on the test set's mean spend, one scalar for each policy (sensitivity
   check, as in the Clover table). No target or reference value enters the
   features.

## Data

- Existing 48k-node traces (copied from `/private/tmp/rd-tm-history-1221`
  to `~/rustduck-data/tm-history-1221`): ladder 120+1, 798 usable / 50
  openings; Clover 10+0.1, 599 / 379 openings.
- New, this session: 200k-node traces from the Clover 10+0.1 match. The game turns were split into
  30-ply chunks with one turn sampled for each chunk, excluding turns already traced. The
  build was `research/learned-tm-clock` with `--features tmlog`, one thread, Hash 16, on the laptop (4 processes,
  fixed nodes, about 2 hours). **3,690 Clover turns from 396 openings** and 843 ladder turns, saved in
  `~/rustduck-data/tm-history-1221/200k/`. The 200k nominal budget is closer to real 10+0.1 node counts than
  the earlier 48k.

## Results

Clover openings split in half at random (seed 11). Training uses the other half plus the 843 ladder turns
(2,718 positions, 248 openings). The holdout has **1,798 turns across 198 openings**, which meets criterion (2).
Every learned policy multiplies the 25% rule, as it would ship. All policies are matched to the
current rule's mean spend. Loss deltas are absolute, with a 95% opening bootstrap.

| Policy (x 25% rule) | Spend | Loss | Δ vs 25% rule, 95% | Turns changed |
|---|---:|---:|---|---:|
| Current rule (no clock term) | 0.899 | 0.004633 | [−0.000098, +0.000095] | 9 |
| 25% clock rule | 0.901 | 0.004636 | — | 0 |
| Hindsight oracle (≤ current spend) | 0.336 | 0.000486 | [−0.005066, −0.003330] | 255 |
| Linear, own clock | 0.900 | 0.004591 | [−0.000156, +0.000058] | 13 |
| Linear, both clocks | 0.898 | 0.004591 | [−0.000156, +0.000058] | 13 |
| Tiny net (8 units), own clock, seeds 0/1/2 | 0.898–0.900 | 0.004266 / 0.004514 / 0.004497 | [−0.000921, −0.000037] / [−0.000280, +0.000017] / [−0.000300, −0.000010] | 16–17 |
| Tiny net, both clocks, seeds 0/1/2 | 0.898–0.900 | 0.004538–0.004539 | about [−0.000245, +0.000025] | 15–17 |
| Hand rule: extend by runner-up node share | 0.898 | 0.004697 | [−0.000197, +0.000398] | 17 |
| Hand rule: extend by |score swing| (k 0.5) | 0.901 | 0.004272 | [−0.000967, +0.000043] | 19 |

Two of three seeds of the own-clock net excluded zero, by a small margin. These were picked from 15 policies, and the
net's gain varied by a factor of three between seeds. A **pre-specified replication** used a 10-seed ensemble of the
same net. Each direction of the split is a separate test:

| Split | Holdout | Ensemble vs 25% rule | Δ 95% | Changed |
|---|---|---:|---|---:|
| A (as above), own clock | 1,798 / 198 openings | **−3.0%** | [−0.000296, −0.000006] | 17 |
| A, both clocks | same | −2.3% | [−0.000253, +0.000013] | 16 |
| B (halves swapped), own clock | 1,877 / 198 openings | **+5.1%** | [−0.000335, +0.001141] | 18 |
| B, both clocks | same | +2.3% | [−0.000490, +0.001046] | 23 |

The gain does not replicate: it flips sign when the halves are swapped. Every policy moved 16–23 of about
1,800 turns. Clock inputs never helped, as the method review predicts. On the 48k sets, the earlier
numbers reproduce exactly: ladder self-holdout tiny net 0.001338 vs current 0.001654 from 2 changed turns, and
Clover tiny net 0.007065 vs 0.007654.

## Decision

**Closed.** No pre-specified model beats the 25% rule with an interval that excludes zero and replicates.
This is the third negative, after 11 Dec (+2.8% [−1.0, +6.8], 2,849 positions) and the 21 Dec 48k screens. The
offline objective cannot price the clock, so the opponent-clock idea cannot be tested this way. Reopen only
with a method that measures game outcomes. The SPSA below is that method. Do not reopen it with more offline traces of
the same kind.

## Replacement: tune the rule on game results

The model has a working stopping rule (stability scale, score-drop
extension, node fraction, base allocation, opponent clock, hard limit), but
its constants were set by hand or one at a time. Tuning them all together on game results
uses the right objective, including the clock value that the offline replay cannot see.
Branch `tm-spsa-1221` (1a2cfbf0, bench 121535, not for merge) makes the five
stability scales and the hard-limit factor tunables, and turns the `tune`
feature on by default so OpenBench's `make` build advertises them.
**OpenBench tune 26**: 12 parameters, 10+0.1, Hash 256, 1,500 iterations x
8 pairs (24,000 games), priority −1 (idle capacity only). Its final values go
to a clean branch with constants and through CI STC/LTC. Any SPSA verdict is
read only from CI.

## Hard-limit aborts (from the laptop clock-gap logs)

In the 5,708 exact-clock turns (6s+0 and 8s/4s+0), 1.3–1.4% of turns ended at
the hard limit with more than 30% of their time in an unfinished
iteration. That time totals 1.5–2.4% of all thinking time. The last
completed iteration of those turns sat at a median 0.66–0.78x the soft
target, so these are iteration blow-ups (typically a fail-low re-search),
not iterations started late. A "don't start an iteration you can't finish"
rule would not catch them. Using the aborted iteration's partial result is the only lever, and
it is bounded by about 2% of time. Not built; recorded here.
