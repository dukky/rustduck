# Can a full-size q4 net start from the shipped net's rows? Small-net test (22 Dec 2026)

Small nets (hidden 128, `minifit`), which ranked e2, e4, s4 and q4 as the big nets did. Two stages in the full-size proportions:
stage 1 `kb16m-s4` and `kb16m-q4` from a one-bucket net (120M positions, factoriser, lr 5e-4); stage 2 (60M more, no
factoriser, lr 1.25e-4) for: `ship` = s4 continued (how the shipped net was made), `q4-full` = q4 continued (all from the
start, 32 GPU hours at full size), `remap` = q4 from the stage-1 s4 rows (12 GPU hours), also at 2x and 4x the rate.

Rules, fixed before any number (21:26 UTC):
- Valid if `q4-full` beats `ship` by more than 2 standard errors on val-g19 and val-t80-mar, in both seeds.
- The remap route is recommended if one rate, the same in both seeds, beats `ship` by more than 2 standard errors on both
  sets in both seeds and keeps at least half of `q4-full`'s mean gain. Otherwise only the full route is worth a big run.

Added 21:45 UTC, before any number: a third route, going on from the 1/10 net `q4-s1`: stage 1 of 12M positions, then the same
60M at 1x, 2x and 4x the rate (`short`). Read against `ship` of the same seed by loss, so with seed noise (about 1e-5).

Changed 21:55 UTC, before any loss on a val set: the server is 4x slower than planned, so stage 1 is 60M positions and stage 2 30M (6M
for the short route), and `remap` runs at 1x and 4x only.

## Result (23:15 UTC)

Gain over `ship` x1e-6, +- one standard error, seeds 1 / 2. val-g19: `q4-full` +86 +-21 / +73 +-20, `remap` +58 +-16 / +49 +-16, `remap-x4` -74 / -106.
val-t80-mar: `q4-full` +58 +-12 / +53 +-12, `remap` +34 +-9 / +28 +-10, `remap-x4` -76 / -52. The test is valid and `remap` passes. `short` (seed 1) is 758
and 340 behind `ship`. **Limit:** here the remapped start beats the s4 net it came from; at full size it is 0.00034 worse on val-g19.
