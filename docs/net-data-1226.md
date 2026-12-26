# Data mix of the next big net: five 1/10-scale nets (26 Dec 2026)

Written before the first arm started. Owner's go: 26 Dec.

**Control: `a-s1`** (23 Dec, `kb64-a`, 32-wide first layer with linear output, seed 1, 6.83B trained positions). Same data, order, schedule and king layout as the
main stage of the shipped net, but the older final layers. The 1/10 net with the shipped layers (`both-arm-s1`) stopped at 28% and has the older king layout, so it is no control.
All arms: the control's command, seed 1; only the `--data` list and its weights differ.

**How the shares are made.** The trainer draws from files in proportion to their size. The new option `--data-weight` (`tools/nnue-trainer`) sets how often a file's chunks are
visited per pass. Without it the trainer gives the control's net byte for byte (CPU, 8 batches; the run script repeats this on the GPU over 200 batches).

Today's pool, counted from the chunk headers: 21.219B positions, **own 42.8%** (pool8 15.1%, newer own 27.7%), **Lc0 2024 57.2%**.
A run reads 7.76B positions; WDL-skip drops about 12% of them. Shares of what is read, from the trainer's own order (`stream-plan`):

| arm | pool8 | newer own | Lc0 2024 | Lc0 2023 | each position read, on average (highest group) |
|---|---|---|---|---|---|
| control | 15.1 | 27.7 | 57.2 | | 0.37 |
| `lc0-2023` | 15.1 | 27.7 | 28.6 | 28.6 | 0.37 |
| `own-25` | 8.8 | 16.2 | 75.0 | | 0.48 |
| `own-60` | 21.1 | 38.9 | 40.0 | | 0.52 |
| `no-old` | | 32.6 | 67.4 | | 0.43 |
| `newer` | | 42.8 | 57.2 | | 0.57 |

No position is read twice in any arm. The unused gen-15 files (610M) are left out of `newer`: they are not needed, and without them `newer` and `no-old` hold the same files and differ
only in shares. WDL-skip drops 13.7% of pool8, 10.2% of the newest own files and 12-13% of Lc0, so the trained shares differ from the read ones by about half a point.

**2023 against 2024 (Lc0).** Same converter, filters and score scale. Kept 60.5-60.8% against 60.9%. Score against result (k in sigmoid(k x score / 400)): 1.41-1.42 against 1.39-1.41.
A real difference in the games: June and July 2023 have 56-57% draws, later 2023 59-60%, 2024 60-61%. No hidden change of scale.

## Rules

- Games decide: 4,000 each at 100k fixed nodes against `a-s1`, about +-6 Elo. An arm between about 0 and +8 plays 4,000 more against `a-s2` (guards against a lucky control, not a lucky arm).
- Losses decide nothing. val-g19 and val-g13 are own positions, T80 March is Lc0: a mix with more of one looks better on that one by construction.
- One seed per arm. Two seeds of the material mix were 4 Elo apart (+6.4, +2.4).
- **Age or share?** `newer` against the control: only the age of the own data. `newer` against `no-old`: only the share (42.8 against 32.6% own). `own-25` and `own-60` give the curve over the share.
  `no-old` alone mixes both; its share effect should lie between `own-25` and the control.
- Not answered: more data. A run reads each position less than once. **A full run reads about 124B positions: each about 5.8 times today, each newer own position about 8 to 9 times without pool8 at
  the same share.** That, after `no-old` and `newer`, decides whether new self-play is worth making.

**What earlier tests lead us to expect.** At 1/30 scale own data only lost 15 and Lc0 only lost 27.7 Elo; a curve through these and today's mix gives about -7 for `own-25`, -4 for `no-old` (share alone)
and +2 for `own-60`. Three points, so a rough guide. pool8 out, November nets: +6.7 [-0.7, +14.1] and -3.2 [-9.5, +3.1]. More 2023 months in an earlier full net: +0.7 [-2.4, +3.8].

Order: `lc0-2023`, `own-25` (from 15:00 UTC), `own-60`, `no-old`, `newer` (from 21:00). Scripts: `scripts/diag/net_data_run.sh` (training), `net_data_engine.sh` (check against the trainer, bench),
`net_data_ship.sh` and `net_data_match.py` (match). A plain 1/10 net is 151 MB and does not fit 8 bits, so it goes to OpenBench as a network; both sides use engine 54b8bd2b.
