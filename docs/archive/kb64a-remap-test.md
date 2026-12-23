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
