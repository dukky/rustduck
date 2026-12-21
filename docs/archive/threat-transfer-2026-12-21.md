# Threat net: why the fixed-node gain does not show in timed play (21 Dec 2026)

Question: `threat-net-ci` (565ae222: full-size continuation net with 768 en-prise threat rows into the
head's L1) beat main at 200k fixed nodes, but CI STC rejected it (−0.44 [−4.22, +3.33], 8,648 games).
Why, and is there a version that wins at real time controls?

## Verdict

**Cause: mostly the real speed cost, which is about 2–3x what the plan said and depends on load; the
rest is within noise. Evidence: moderate.** The fixed-node gain was also overstated by its best run.

1. The pooled fixed-node gain vs main is **+7.3 ± 3.7** (tests 8, 9, 17). It is not +9.0: test 17
   (Hash 16, the actual branches) read +4.6 ± 5.9.
2. In real OpenBench games the threat side searches **2.3–3.7% fewer nodes per second** on loaded
   machines (VPS AVX2 and the loaded desktop) and **6–8% fewer** on the desktop when it was less
   loaded (base NPS ~1.9M). The plan's "+1.3–1.4% search cycles" is refuted for games. At 76 Elo
   per doubling (`docs/ovh-vps-2026-12-18.md`), 3% costs ~3 Elo and 6.5% ~7 Elo.
3. Timed results vs main, pooled (CI + tests 13, 15): **+0.1 ± 3.1**. Fixed-node minus a 3% speed
   cost predicts about +4; the remaining gap is +4.0 (z = 1.6): not significant.
4. Time management, hash and adjudication are not the cause (details below).

So the threat inputs are a real eval gain of roughly +5–8 Elo at equal nodes. At STC on the
OpenBench and CI machines they cost about 3 Elo of speed, and on a fast, unloaded core (CCRL-like) about 7.
The net result is about 0 to +3 at STC: too small for SPRT [0, 5], and possibly negative on fast hardware.

## Evidence

### Real NPS in games (OpenBench PGNs, fastchess `n=` and time per move)

The workers keep their PGNs (`~/obworker/src/Client/PGNs` on the desktop, `/proc/<fastchess>/cwd/PGNs`
on the VPS). Per game: dev NPS / base NPS from total nodes and total time over moves with n > 1. Both
engines play the same positions in the same process tree on the same machine at the same time, so the
ratio is paired. 16,192 games from tests 13, 15, 17, 18 and 19.

| Test | Pairing, limit | Games | dev/base NPS | Time used dev/base | Depth dev−base |
|---|---|---|---|---|---|
| 13 | threat vs main, 10+0.1, H16 | 2,188 | **−3.00%** [−3.23, −2.78] | −0.12% | −0.007 ± 0.026 |
| 15 | threat vs main, 10+0.1, H256 (london) | 2,112 | **−2.86%** [−3.09, −2.63] | −0.04% | −0.035 ± 0.026 |
| 17 | threat vs main, 200k nodes, H16 | 3,471 | **−2.51%** [−2.79, −2.23] | +2.81% | +0.044 ± 0.019 |
| 18 | threat vs control, 200k nodes, H16 | 3,684 | **−2.66%** [−2.85, −2.46] | +3.03% | +0.059 ± 0.019 |
| 19 | threat vs control, 10+0.1, H16 | 4,737 | **−5.07%** [−5.24, −4.90] | −0.02% | −0.110 ± 0.017 |

By machine: VPS (AVX2) −2.3% to −3.3% in every test; desktop (AVX-512) −2.5% (test 17, base NPS
~1.25M, desktop busy) but **−6.3% ± 0.24 in test 19** (2,897 games, base NPS ~1.9M, desktop less
loaded); the one loaded test-19 batch (base NPS 0.78M) read −4.7%. The extra per-eval work (two full attack
maps for the en-prise mask, plus the row adds) is compute, so its share grows when the memory-bound
rest of the eval runs faster. Paired synthetic run on the desktop (one pinned core, 16 UHO positions x
1.5M nodes, interleaved, AVX-512, `go nodes`, Hash 16; the desktop rebooted twice during the runs,
so only complete runs are quoted): one pinned copy with the OpenBench worker running, **−6.4% [−8.3, −4.4]**
(10 rounds, median −5.4%); four copies at once (more contention) **−4.0% [−4.5, −3.5]** (6 rounds).
Same direction as the games: the cost is larger when the core is less contended.

By game phase (tests 13 and 17) the cost is largest with the most pieces on the board: −3.4% in
plies 0–19, −2.9 to −3.3% in plies 20–39, falling to −1.0 to −1.6% after ply 100. Those early phases
are where most games are decided.

At OpenBench STC both engines average ~197k nodes per move, about the 200k fixed-node budget. So the
fixed-node and timed tests compare the same search depth; "the gain only exists at low depth" cannot explain
the gap at STC.

### Hypotheses checked

- **Speed cost larger than claimed: confirmed** (above). The "+1.3–1.4% search cycles" figure came
  from `perf` on bench with start-up subtracted; it does not match game NPS. The earlier "+9–12%" and
  Warsaw "−11% bench NPS" were start-up-diluted or noisy and are not right either.
- **Depth identical, so speed is not the cause (plan, CI PGN analysis): refuted as an argument.** A 3%
  NPS loss moves mean depth by only −0.01 to −0.04 ply in these games, so equal depth to 0.01 ply
  cannot exclude it.
- **Time management: refuted.** The threat side uses the same total time per game (−0.12% to +0.0%,
  intervals ±0.3%) and the same nodes share; no allocation shift.
- **Hash: no evidence.** Fixed nodes H16 (17) +4.6 ± 5.9 vs H64 (8+9) +9.0 ± 4.7; timed H16 (13)
  +7.2 ± 8.1 vs H256 (15) −3.9 ± 7.6. The differences are well inside noise.
- **Selection artefact: partly.** Test 8 (+4.9) was extended by test 9 (+11.0); the +9.0 quoted
  is their pool. With test 17 the fixed-node estimate is +7.3 ± 3.7.
- **Adjudication: not a cause.** CI resigns at 600 cp, OpenBench at 400; both apply to both arms, and
  OpenBench's own timed vs fixed-node pair (13 vs 17, same adjudication) agrees (+7.2 vs +4.6).
- **Engine correctness: confirmed OK.** Default start-up loads the embedded rows (evalhash with
  defaults = with `ThreatFile net/threats.bin` = 57ef29c8…; `zero` = `none` = 4bdfd234…). Threat
  features are recomputed from the board on every net eval, so there is no incremental state to drift;
  both head paths (fused update and materialise) consume the offset once. Bench 115791 matches the
  trailer.

### Confound in test 19 (threat vs control, 10+0.1)

`control-net-ci` (29727754) sits on main after `8d19b950`, the opponent-clock time rule (+5.5 [1.5, 9.5]
STC); `threat-net-ci` (565ae222) predates it. The only source difference besides the threat code is that
rule. So test 19 compares threats **plus a 5.5 Elo time-management handicap**. Corrected, threat vs control
at STC is about **+3.1 ± 6.5**, consistent with +7.7 at fixed nodes (18) minus the speed cost. Tests 17,
13, 15 and the CI run (threat vs `trial-base-main` 6ce7ffa6 / main 12f11fa7) have identical search code.
Test 18 (fixed nodes) is unaffected.

### Pooled numbers (pentanomial, from the OpenBench DB at 16:00 UTC)

| Group | Elo |
|---|---|
| Fixed nodes vs main (8, 9, 17) | +7.3 ± 3.7 |
| Timed vs main, OpenBench (13, 15) | +1.3 ± 5.6 |
| Timed vs main, all (CI, 13, 15) | +0.1 ± 3.1 |
| Gap fixed − timed | +7.2 ± 4.8; minus 3.2 for speed: +4.0 (z = 1.6) |
| Threat vs control, fixed nodes (18, final 4,660 games: W1129 D2499 L1032) | +7.2 |
| Threat vs control, 10+0.1 (19, final 5,736 games: W1333 D3050 L1353) | −1.2; +4.3 after the clock-rule confound |

## Is there a version that wins at real time controls?

Not this one, at STC. What would:

- **Cut the per-eval cost.** The en-prise mask needs both sides' full attack maps (all slider lookups)
  on every net eval. Main search already builds the opponent's `threat_maps` at quiet-ordering nodes;
  qsearch evals (most evals) do not. A cheaper mask needs retraining (fewer inputs, for example
  pawn/minor attacks only, which avoid most slider lookups). At ~1% cost the current net would be worth about +5 at STC.
- **Separate the threat value from the continuation training.** Threat vs control at equal nodes is
  +7.7; threat vs main +4.6 to +7.3. Test 20 (control vs main, 200k) says whether the longer training
  cost Elo; if so, threat rows on an equally strong base would be worth more.
- **Longer time controls.** Speed costs less Elo per percent at longer time controls, and eval gains usually hold. OpenBench
  test 25 measures this directly.

## OpenBench changes

- Stopped (finished, results kept) **test 18** (enough for attribution) and **test 19** (confounded by
  the clock rule, so more games do not help). The coordinator had already stopped 12–15 and 17.
- Kept test 20 (control vs main, 200k) and 21 (control vs main, 10+0.1): they say whether the longer
  training itself lost Elo.

## OpenBench test queued

- **Test 25:** `threat-net-ci` vs `trial-base-main` (identical search code; only the net and threat rows
  differ), **40+0.4, Hash 256**, Threads 1, UHO book, 4,000 games, priority 0, fixed games (no SPRT).
  Read: the Elo vs tests 13/15 (10+0.1). If LTC is clearly above STC (for example ≥ +5 with the interval
  above 0), the threat net is an LTC/CCRL candidate and worth a cost cut. If it is ~0, drop this net and
  carry threats only into a from-scratch generation with a cheaper mask. Also read the per-game NPS ratio
  from the worker PGNs (`scripts` below) to see the cost at LTC.

## Recommendation

Do not ship `threat-net-ci` on the STC evidence. Keep threat inputs as an idea: the gain at equal nodes is
real (+5–8), and the blocker is a 3–7% load-dependent speed cost. Next: test 25 (LTC); then, if
it is positive, a cheaper-mask design screened at 1/30 with **in-game NPS** as the cost gate (not bench perf).
Gate any future threat net on an unloaded-machine NPS check too, since that is where the cost is largest.

## Reproduce

Scripts (agent scratch, not committed): `ana.py` (per-game NPS/time/depth ratios from fastchess PGNs
with `n=`), `pool.py` (pentanomial pooling), `npspair.py` (paired `go nodes` NPS, A/B alternating per
round, `taskset`-pinned).
