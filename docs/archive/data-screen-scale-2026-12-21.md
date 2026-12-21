# Data screen: what 1/30 and 1/10 consume, and whether the fresh VPS data can answer it (21 Dec 2026)

Question (20 Dec process audit, item 2): repeat the unique-data screen at 1/10. Neutral 5k-node VPS self-play
replaces an equal number of positions in the existing mix. Total updates, phase distribution and seeds are
matched, game ranges are checked for overlap and validation is frozen. The audit sets no replacement share.

## What a run consumes

| tier | samples (updates x batch) | pool design | positions in pool | passes |
|---|---|---|---|---|
| full (shipped recipe) | 8 x 8.54B = 68.3B | all 116 sources | 21.22B | ~3.2 |
| 1/10 (`cal10.sh`, 20 Dec) | 6.831B | all 116 sources, streamed | 21.22B | ~0.32 |
| 1/10, repetition-matched | 6.831B | fixed chunk subset `RD_CHUNK_KEEP=102/1000` | ~2.17B | ~3.15 |
| 1/30 (`schedscreen.sh` arm A) | 2.277B | fixed chunk subset `34/1000` | 0.724B (log) | ~3.15 |

The 116-source pool is 64% own self-play (pool8, ci9, local; sources 0-110) and 36% T80 (5 months,
sources 111-115), by bytes. Throughput at the 1/10 recipe was 1.29M pos/s (about 90 min per arm).

## What fresh data exists (verified 21 Dec)

The data comes from 13 packed VPS files, seed 900001, 5,000 nodes, with disjoint and contiguous game ranges.
Copies are on the gateway (`/home/duk/datagen/ovh-vps-2026-12-19`, `-20`). The desktop's E-drive copy
(`/mnt/e/vps-1220`) was lost when E failed on 21 Dec. On the desktop's `/` (sha256-checked 21 Dec): the four
19 Dec unscaled files in `~/rustduck-data/vps/900001`, the seven 20 Dec files in `~/rustduck-data/vps/900001-20dec`.

- **Neutral labels, usable:** 252.3M. The 19 Dec batch is 140.9M (game indices 0..1,457,000), made by a binary
  older than label scaling (`labelscale: none`). The 20 Dec batch is 111.4M (1,697,000..2,977,000), made by
  `datagen-raw` 4f7c431 (`1024/1024`).
- **Excluded:** 23.1M `-ls910` (games 1,457,000..1,697,000, binary baef104, labels 10% low). They were identified
  from the `.stats` sidecars and file names, not a slope check.
- The handoff's "231M" omits the 23M ls910 data (fine) but also undercounts the 20 Dec batch (111M, not 67M).
- The 140.9M batch is the "fresh-raw" set already used in the 19 Dec 1/30 round 3, a pure fresh-vs-old comparison.
  It has never been in a production pool.
- `val-g19` (`val-current.bin`) is neutral (16 Dec, before label scaling). It is 5k-node self-play like the VPS
  data, so its loss favours a fresh-data arm. Report `val-t80-mar` beside it.

## Replacement share and power

The 21 Dec handoff's figures (230M at 1/30, 680M at 1/10) are 10% of the *samples* of a streamed run. Both the
10% and the streamed design were that agent's own assumptions. In the repetition-matched design, which mirrors
the full run's ~3.2 passes, 252M fresh positions replace at most **11.6%** of a 1/10 pool (35% at 1/30).

How big could the effect be? At 1/30, doubling the unique pool at equal compute gave +27.7 and +30.8 Elo
(2,000 games each, 200k nodes). At full scale, about 3x unique T80 at equal samples gave +5.3 +- 3.9, or about
+3 per doubling. Take the worst case, fresh data worth nothing. An 11.6% replacement then behaves like 0.88x
the data, a loss of 0.18 doublings: about -5 Elo at 1/30's rate, -0.6 at full scale's. A 2,000-game match
resolves about +-8. **A 1/10 screen with the data we have cannot tell "fresh as good as the mix" from "fresh
worthless" in games.** The val-loss gap would be near the seed noise (1/30: width gap 0.0003, seed gap 0.00003).

A detectable contrast needs about 40-50% replacement at 1/10, roughly 1B fresh positions. Measured fleet rate
from the sidecars: london ~805, warsaw ~700, plumstead ~510, canada ~490, barking ~390 pos/s, about 2,900
pos/s (~250M/day). That is ~3-4 days of the whole fleet, which now runs OpenBench.

## What the decision needs

The screen's purpose is to decide whether to restart datagen. The full-scale number answers that already. The
fleet adds ~250M positions per day, ~1.2% of the 21.2B pool. At about +3 Elo per doubling of unique data, that
is ~0.05 Elo per fleet-day even if the fresh data is as good as the mix. A day of the fleet on OpenBench is
worth far more (thousands of games for search and net decisions). The 1/30 round 3 (19 Dec) already found
fresh data no better per position than our older self-play (+0.7 +- 9.3, 4 passes each).

**Recommendation:** do not spend GPU on the 1/10 data screen with today's data, and keep the VPS on OpenBench.
Reopen it only if datagen becomes free (e.g. capped CI datagen in idle windows) and ~1B neutral positions
accumulate. The 1/10 repetition-matched design is ready. The trainer patch `RD_CHUNK_KEEP_SRC` (per-source keep
rates, nested inside the control's subset) is built on the desktop as `bin/nnue-trainer-cuda-ftsub2`.

## Trainer loader threads at the production shape (21 Dec, desktop 1080 Ti at its 150 W cap)

This test checks the claim behind `715c322f` (default 6 loader threads) and its revert `8c83980e`. It used the
main trainer (`17989f08`) at the production shape and flags: kb16m-s4, H1536, `--half`, pairwise head, batch
16384, stride 4, 64M shuffle buffer, the 116-source pool. Four runs were interleaved (0, 6, 0, 6 threads),
10 minutes each, with the OpenBench worker running (load 7-11 on 12 threads). Rates are the trainer's
per-minute progress lines after the first two minutes.

| loader threads | run | steady rate (M pos/s) |
|---|---|---|
| 0 | 1 | 1.11 (7 readings, all 1.11) |
| 6 | 2 | 1.09-1.10 |
| 0 | 3 | 1.11 |
| 6 | 4 | 1.09-1.10 |

The GPU ran at 99% utilisation and ~143 W of its 150 W cap throughout. **At the production shape the GPU is
the limit, not the data producer, and extra loader threads change nothing at steady state** (6 threads ~1%
slower, within noise; they only shorten the first minute). Two earlier figures of 597k (0 threads) and 965k
(6 threads) used batch 32768. They do not describe production runs, so reverting the default was harmless. Faster
training now needs kernel work (or a higher power cap, which is the owner's call). An nvprof breakdown at this
shape is chained after the calibration arm.

### Kernel profile at the production shape

Setup: nvprof plus the trainer's built-in profiler (`NNUE_CUDA_PROF=1`), main trainer, kb16m-s4, batch 16384,
40M samples from pool8, 150 W cap.

- **GPU time ~14.4 ms per batch vs 14.6 ms wall: GPU-bound.** Host batch preparation (5.1 ms) is hidden behind
  the GPU.
- Kernel shares per batch:

| kernel | ms per batch | share |
|---|---|---|
| FT Adam (`adam_ft_r`) + lazy catch-up | 3.5 + 1.15 | ~32% |
| `backward_ft` | 3.9-4.4 | 25-30% |
| `forward2_half` | 3.0 | ~20% |
| `head_forward_g` | 2.1 | ~14% |
| host-to-device copies | | 2% |

- The earlier profile's 15% host-to-device share and 9-21% GPU-busy figures do not hold at this shape.
- On a 40M-sample run, start-up dominates: 0.92M pos/s overall at 0 loader threads vs 1.09M at 6. This is why
  short runs made loader threads look important.
- The next speed lever is the FT optimizer and `backward_ft`: for example, fuse the row-sparse Adam into the
  FT backward pass, or cut the catch-up cost. Keep the output bit-identical to the current kernels.

## Proxy calibration at 1/10 (21 Dec, running)

All arms use the `cal10.sh` recipe and binary (`nnue-trainer-cuda-ftsub`), seed 1, with one change from the base
`l05`. Base `l05` (20 Dec): val-g19 0.019463. Its copy survived the E-drive failure
(`~/rustduck-data/nets-backup-1221/rd-cal10-1220`).

| arm | change | full-scale answer | val-g19 | val-t80-mar | games vs l05 (200k nodes, Hash 256, UHO, 2,000) |
|---|---|---|---|---|---|
| ws0 | `--wdl-skip 0` (base 4) | skip 4 +14.3, skip 2 +11.0/+11.2 vs none | 0.019800 (+0.00034, worse) | 0.024026 | **-13.4 [-21.5, -5.2]** (test 33: 2,002 games, W444 L521 D1037, pentanomial 9/290/480/213/9). Matches full scale in sign and size: **pass** |
| len15 | 1.5x samples (10.25B) | +12 (20 Dec continuation); -4.0 [-10.2, +2.2] (control-net-ci STC, 21 Dec) | training | | queued |
| sub102 | fixed 102/1000 chunk subset (~2.17B positions, ~3.15 passes) vs the whole pool streamed (~6.8B unique) | ~3x unique T80 at equal samples +5.3 +- 3.9 | queued | | queued |

Training results land in `~/agent-runs/gpu1221/{cal10ws,cal10len,cal10sub}/summary.log` on the desktop. Games run on
OpenBench: N=200000, Hash 256, UHO, priority 1, 2,000 games.

- **Engine:** branch `cal10-ob-6c9db3d` at `1954ffb0` (6c9db3d plus the OpenBench build commit; kb16m layout).
- **Nets:** OpenBench Networks `cal10-l05` (ED502ED6, bench 173672) and `cal10-ws0` (4FBC1A34, bench 202181).
  len15 and sub102 are uploaded the same way when their training finishes.
