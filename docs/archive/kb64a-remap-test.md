# Can a full-size kb64-a net start from the shipped net's rows? Small-net test (23 Dec 2026)

The test of [`q4-remap-test`](https://github.com/dukky/rustduck/blob/q4-remap-test/docs/archive/q4-remap-test.md) with `kb64-a` in place of `kb16m-q4`:
same data files, sizes and rates. Small nets (hidden 128, `minifit`). First a common one-bucket start (100M positions, seed 9). Stage 1: `kb16m-s4` and
`kb64-a` from it (60M, factoriser, lr 5e-4). Stage 2 (30M, no factoriser, lr 1.25e-4): `ship` = s4 continued (how the shipped net was made),
`a-full` = kb64-a continued (route B, 32 GPU hours at full size), `remap` = kb64-a from the stage-1 s4 rows (route A, 12 hours).
The same positions in the same order for all nets of a seed. Seeds 1 and 2.

Rules, fixed before any number (23 Dec, 09:25 UTC, pushed before the first run started):
- **Valid** if `a-full` beats `ship` by more than 2 standard errors on val-g19 and on val-t80-mar, in both seeds.
- **Route A** if `remap` beats `ship` by more than 2 standard errors on both sets in both seeds and keeps at least half of `a-full`'s mean gain
  on each set (mean of the seeds). **Otherwise route B** is the only one worth a big run.
- val-g13 and the untrained `remap-start` are printed for information and decide nothing.

(Data files cut to whole chunks before the runs; two starts before that ended without training anything. H1 = 32 head, as in the big nets.)

## Result (23 Dec, 11:14 UTC): valid, and route A fails

Gain over `ship`, loss x1e-6, +- one standard error, seeds 1 / 2:

| | val-g19 | T80 March | val-g13 (information) |
|---|---|---|---|
| `a-full` (route B) | +116 +-28 / +108 +-27 | +65 +-15 / +57 +-15 | +103 +-31 / +71 +-31 |
| `remap` (route A) | +81 +-21 / +53 +-21 | +23 +-11 / **+21 +-11** | +40 +-22 / +18 +-22 |
| `remap-start`, untrained | -295 / -135 | -143 / -157 | -229 / -165 |

- Valid: `a-full` is 3.8 to 4.3 standard errors ahead everywhere.
- **Route A misses both of its conditions, on T80 March:** seed 2 is 1.9 standard errors ahead (more than 2 needed), and the mean keeps 37% of route B's gain (50%
  needed; val-g19 keeps 60%). By the rule only route B is worth a big run. Full log: `kb64a-remap-test.log`.
