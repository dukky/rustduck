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
Copies are on the gateway (`/home/duk/datagen/ovh-vps-2026-12-19`, `-20`) and on the desktop's E drive.
The four 19 Dec unscaled files are also in `~/rustduck-data/vps/900001` on `/`.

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
