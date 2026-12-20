# Reduced quiet move replays, 20 December 2026

**Decision.** Early moves that narrowly fail low are worth studying. There
is insufficient evidence to spend extra search on them in games. In the
held-out sample a targeted extra ply found more confirmed reversals per
probe than uniform sampling, but fewer per million extra nodes. The uniform
estimate rests on a single confirmed event. A local reversal can still
leave the root move unchanged.

| Sampling | Roots | Replays per arm | Extra ply, hits / confirmed | Full depth, hits / confirmed | Confirmed per million extra nodes, one / full |
|---|---:|---:|---:|---:|---:|
| Uniform, development | 34 | 680 | 1 / 0 | 0 / 0 | 0 / 0 |
| Uniform, held out | 21 | 420 | 3 / 1 | 2 / 2 | 583 / 321 |
| Early and close, development | 34 | 850 | 10 / 6 | 15 / 10 | 322 / 246 |
| Early and close, held out | 21 | 525 | 13 / 10 | 16 / 13 | 483 / 353 |

Each run enumerated reduced quiet fail-lows at remaining depths 6–12
over 55 single-thread searches at 80k nodes, Hash 16. The roots comprise
24 openings (startpos lines extended 14 plies at 3k nodes per move) and
31 historic misses. Two positions share a game and stay in the same split.
The second pass selected ranks 1–8 and margins at most 25 internal score
units after inspection of the development sample. That selected 12,315
of 390,177 eligible visits. The two passes overlap. Do not pool them.

Sample without replacement within each root. Replay from a clean game
until the selected reduced probe finishes. Verify matching keys, move,
node count, window, reduced score and history scores. Run a null-window
verification at reduced depth plus one or normal depth, using the usual
verification cut-node flag, then stop. Repeat with one ply beyond normal
depth if either score exceeds alpha. A confirmed reversal exceeds alpha
again at that depth. Each root also gets duplicate unchanged controls.
The denominator weights each sampled visit by population/sample size and
counts only its extra search, excluding offline confirmation and replay.
This measures additional verification after the reduced search. Reducing
less from the outset could behave differently.

The targeted held-out full-depth confirmations span nine games. Verifying
every targeted visit at full depth would cost an estimated 278,724 extra
nodes on 1.68M held-out nodes before downstream tree changes. The next
useful comparison is direct one-ply relaxation on identical pre-probe
prefixes at matched cost, then a root-impact check on fresh games.

## Refresh work

The two censuses agree for each position. Across 4.4M nodes, 197,728 of
638,450 perspective refreshes needed multiple chunks. Intermediate output
stores totaled 693,949,440 logical bytes. These are cache writes, not a
measurement of DRAM traffic. A variant against d787e791 performing only
the final destination store for narrow rows matched the eval hash, bench
12/13, perft and selftest 200. Across 36 randomized blocks on one pinned
AVX2 vCPU, candidate vs geometric mean of duplicate baselines averaged
+0.01% NPS (median +0.31%, SD 3.30 points, approximate 95% half-width
1.12 points). Duplicate ratio averaged +0.10%, SD 7.12 points. No submission.

## Reproduction

Diagnostic branch based on 3dabd382. Run from its root on x86-64.

```sh
RUSTFLAGS="-C target-cpu=native" cargo build --release --features probe-quiets
python3 scripts/diag/probe_quiets.py --workers 3 --samples 20 > /tmp/rd-all.jsonl
python3 scripts/diag/probe_quiets.py --workers 3 --samples 25 --mode near > /tmp/rd-near.jsonl
python3 scripts/diag/probe_summary.py docs/archive/probe-{all,near}-1220.jsonl
```

The archived JSONL includes mode and budget for both passes. Counts are
eligible visits, refreshes, multi-chunk refreshes and intermediate bytes.
Each row is ordinal, parent and child keys, nodes before verification,
ply, depth, rank, reduction, alpha, beta, reduced score, quiet and continuation
history, move, previous move, cut, PV, TT-PV, TT move present, attacked to
unattacked, check, then score and cost pairs for extra ply, full and deeper.
