# C1: cheaper experts band changes (qsearch band freeze, band hysteresis), 21 Dec 2026

Branch `ideas-c1-continue-hyst` (e6e8925f, on main a33c9423). Default-off UCI options, so bench is
unchanged (121535):

- `QsBandFreeze` (check): while the search is in quiescence, a perspective keeps the band of the
  position quiescence was entered from (captures in qsearch never change band).
- `BandHysteresis` (0-9): in the search a perspective changes band only when its faced non-pawn
  material clears the edge by the margin (root band is always exact).
- Build feature `bandstat`: refresh counters printed after `go`/`bench`, and a `bandval <file> <n>
  <margin>` command that evaluates validation positions in the exact band and in the band above.

## Refresh counts (bench depth 13, 13 bench positions, laptop, deterministic)

| mode | nodes | band refresh marks main / qsearch | king marks | refreshes done | per node |
|---|---|---|---|---|---|
| exact (main) | 1,057,859 | 40,663 / 45,821 | 135,251 | 161,977 | 0.153 |
| QsBandFreeze | 993,081 | 36,104 / 0 | 113,100 | 104,095 | 0.105 |
| BandHysteresis 2 | 1,042,956 | 34,233 / 38,293 | 131,129 | 147,756 | 0.142 |
| BandHysteresis 3 | 1,050,472 | 23,302 / 31,039 | 125,712 | 134,089 | 0.128 |
| BandHysteresis 5 | 1,124,592 | 26,530 / 31,673 | 133,606 | 142,068 | 0.126 |

Band marks per node 0.082 (matches the 18 Dec profile's 0.088). Over half of the band changes are in
qsearch, so the freeze removes ~31% of all refreshes; hysteresis removes 7-18%.

## Speed (laptop M3, NEON, `/usr/bin/time -l` instructions retired per node incl. start-up, 3 interleaved runs)

exact 11,448-11,603 (median 11,452); freeze 11,322-11,373 (median 11,370, about -0.7%); hysteresis 3
11,419-11,459 (median 11,427, about -0.2%). Cycles were unusable (laptop at load 100-230 from other
agents). The x86 profile put refreshes at ~7% of cycles, half from band changes, so the cycle saving
on x86 may be larger than the instruction saving here (refreshes are memory-bound), but at most the
~3.5% band share: an upper bound of roughly +3 Elo from speed.

## Eval quality (offline, val-g19, 1,051,838 positions, embedded net)

Each perspective whose faced material is in band b < 3 within `margin` of the next edge up is
evaluated in band b + 1 (the error a freeze or hysteresis makes after a capture crosses an edge);
the exact-band eval was checked equal to the engine's incremental eval. Loss = (sigmoid(eval/400) -
target)^2 on the shifted positions only.

| margin | shifted | loss lambda 0.5 exact / shifted | score-only | mean abs diff |
|---|---|---|---|---|
| 2 | 26.5% | 0.012856 / 0.015436 | 0.004745 / 0.007896 | 162 cp |
| 3 | 36.3% | 0.015823 / 0.018280 | 0.005585 / 0.008329 | 145 cp |
| 5 | 51.2% | 0.014394 / 0.018149 | 0.005390 / 0.008947 | 149 cp |
| all | 77.2% | 0.015657 / 0.022304 | 0.005719 / 0.012148 | 185 cp |

Margin 3 quantiles of |diff|: p25 26 cp, p50 72 cp, p75 164 cp, p90 341 cp; 40% of positions differ by
more than 100 cp. The four band experts are not interchangeable even one step from an edge: each
block only saw its own band in training, and the blocks carry band-specific offsets. For scale, the
whole experts gain over the plain H1536 net (+11.8 Elo STC) came from a val difference of ~0.00005;
the wrong-band error here is ~0.0025-0.003 on the affected positions.

## Games

None played. OpenBench test 34 (QsBandFreeze=true vs off on the same SHA, N=200000, Hash 256, UHO
book, max 2,000 games) was created and then stopped at 0 games. The coordinator asked for this after
the blind C1 agent's independent offline check (40k val-g19 positions) found the same: a neighbouring
or stale band moves the eval 49-67 cp on average and raises score MSE on affected evals by 35-68%, with
a band-refresh ceiling of ~2.3-3% of search time.

## Verdict

**Drop the inexact variants** (qsearch band freeze, hysteresis), on strong offline evidence from two
independent measurements. No games were played: this is offline evidence, not a game result. The cost
is a median 72 cp eval error on a third or more of near-edge positions. The gain is at most ~3% NPS
(~+3 Elo), and on NEON the freeze saved only ~0.7% of instructions. The idea could come back only with
nets trained with overlapping bands, so that each expert is valid a margin beyond its edges. That
would be a training-recipe change for a gain of at most ~3 Elo, so it is not worth a GPU slot now.
Exact refresh speedups (prefetch, a 2-way cache) belong in a speed stack.
