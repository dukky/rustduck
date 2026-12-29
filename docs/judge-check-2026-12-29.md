# Does "loss a move" agree with real Elo? 29 December 2026

Our studies judge a change without games: both engines choose a move at the same positions, a deeper search values the moves, and the
mean difference in expected score (hundredths of a point a move) is turned into Elo with "0.01 = 5 Elo". It was never checked.

## List and rules, written before any measurement (29 Dec, 12:53 UTC)

**Selection.** All OpenBench matches at a fixed 100,000 nodes a move on one thread, one engine against another of ours, whose 95% interval is
at most ±13.5 or at most 30% of the effect. Left out: the same net recipe repeated (191 to 194, all about 0; 77, 78, 161, 169 second seeds), the net on
Leela labels (199, stays out of studies), all move ordering or all late pruning off at once (125, 126, below −100), two other threat nets (179, 182),
tests with unequal nodes (140 to 142), nets that need another build for a pair near zero (61, 74, 167). Matches at 200,000 nodes and on the clock are not mixed in.
No match of our own at half or double nodes exists (76 Elo a doubling is against Clover), so more nodes are a control and not a pair.
Threads: left out, the only match has ±23.

| OpenBench | family | change against base | Elo | games | half |
|---|---|---|---:|---:|---|
| 124 | pruning | c93-rfp v c93 | -83.8 ± 11.2 | 1,006 | X |
| 122 | pruning | c93-null v c93 | -30.7 ± 12.2 | 1,000 | Y |
| 95 | pruning | fdd-m70 v fdd | -9.0 ± 12.5 | 768 | X |
| 132 | pruning | c93-probcut v c93 | -8.2 ± 12.0 | 1,014 | Y |
| 98 | pruning | fdd-m70r85 v fdd | -4.1 ± 11.6 | 1,024 | X |
| 123 | reductions | c93-lmr v c93 | -52.7 ± 15.8 | 624 | Y |
| 128 | reductions | c93-iir v c93 | -11.0 ± 11.6 | 1,010 | X |
| 82 | reductions | 467-own v 467-other | -6.9 ± 7.5 | 2,432 | Y |
| 129 | reductions | c93-lmrcut v c93 | -4.9 ± 11.9 | 1,002 | X |
| 155 | reductions | 476 v 83d | -4.8 ± 5.8 | 4,008 | Y |
| 134 | reductions | a82 v d14 | -1.1 ± 5.7 | 4,010 | X |
| 138 | reductions | 2d5-quick v 2d5 | +0.7 ± 5.8 | 4,006 | Y |
| 153 | reductions | 83d v e56 | +1.4 ± 5.8 | 4,008 | X |
| 136 | reductions | 2d5-slow v 2d5 | +2.4 ± 5.8 | 4,014 | Y |
| 130 | reductions | c93-lmrhist v c93 | +5.2 ± 11.8 | 1,002 | X |
| 127 | extensions | c93-sing v c93 | -40.9 ± 11.9 | 1,006 | Y |
| 113 | extensions | 018-nochk v 018 | -1.4 ± 13.4 | 768 | X |
| 133 | values | c93-hist v c93 | -65.4 ± 12.3 | 1,026 | Y |
| 131 | values | c93-corr v c93 | -37.9 ± 11.8 | 1,002 | X |
| 137 | values | 2d5-ttcred v 2d5 | +1.9 ± 5.7 | 4,010 | Y |
| 205 | smallnets | n-h1024 v n-rel512c | -7.6 ± 5.9 | 4,002 | X |
| 170 | smallnets | n-own25 v n-as1 | -4.3 ± 6.0 | 4,000 | Y |
| 173 | smallnets | n-newer v n-as1 | -3.5 ± 6.0 | 4,022 | X |
| 168 | smallnets | n-lc0 v n-as1 | -1.7 ± 6.0 | 4,000 | Y |
| 171 | smallnets | n-own60 v n-as1 | -0.8 ± 6.1 | 4,002 | X |
| 93 | smallnets | 2a4-cont v 2a4-exp | +4.0 ± 4.1 | 8,010 | Y |
| 62 | smallnets | n-q4 v n-ctl | +6.1 ± 6.2 | 4,006 | X |
| 159 | smallnets | n-mix v n-as1 | +6.4 ± 6.1 | 4,006 | Y |
| 203 | smallnets | n-alone v n-as1 | +7.0 ± 6.0 | 4,000 | X |
| 75 | smallnets | n-as1 v n-ctl | +7.7 ± 6.2 | 4,000 | Y |
| 91 | bignets | g18 v h1536 | -43.8 ± 6.1 | 4,008 | X |
| 120 | bignets | kb64 v 6e2 | +6.1 ± 3.8 | 10,008 | Y |
| 88 | bignets | 2a4 v v10 | +21.0 ± 6.2 | 4,006 | X |
| 175 | bignets | n-wide v n-as1 | +23.8 ± 6.0 | 4,004 | Y |
| 92 | bignets | 2a4-exp v 2a4-ctl | +33.4 ± 6.1 | 4,004 | X |
| 214 | bignets | main v prev | +56.2 ± 6.1 | 4,000 | Y |
| 185 | bignets | n-rel256c v n-as1 | +66.3 ± 6.0 | 4,000 | X |
| 186 | bignets | n-rel512c v n-as1 | +75.8 ± 6.3 | 4,002 | Y |

Arms and options: `research/judge-check-1229/arms.txt`. Halves X and Y: by turns in order of Elo within the families.

- **Positions.** 2,500 book lines (the matches' book), each played out by a neutral engine (main before the threat net, 10,000 nodes a move); from each game four
  positions, one at random in each quarter of its plies, so that the set weighs a game's moves as a game does. The studies took plies 5 and 23 only; phase is a question here.
- **Moves.** Every arm at 100,000 nodes, empty tables, Hash 32, its own binary and net. **Judges:** A = today's main at 1M nodes after the move (as the studies);
  S = Stockfish 19 at 1M nodes, a black box. On part of the set P = main before the threat net at 1M nodes, to test whether a judge favours its own net (pair 214).
- **Value** as in the studies: 1/(1+exp(−cp/300)); S: the same form with the scale that makes its values regress on A's with slope 1. Gain of a pair = mean value of the changed arm's
  move minus the base's, in hundredths of a point; positive is better. Intervals by opening line.
- **Fit.** Elo = b × gain + scatter, through zero, errors on both axes, covariance of pairs with a common arm taken from the same resampling of lines; likelihood intervals for b
  (Elo per 0.01) and for the scatter t beyond chance. All 38 pairs, then those within ±60. Then each family left out, forecast from the rest.
- **Reading.** Sign: right in all pairs beyond 5 Elo whose gain is clear of zero; share right among all beyond 5 Elo. **The measure passes to close ideas** if t is at most 5 Elo and no family's own factor
  differs from the rest by more than a third beyond chance; **to rank** if t is at most 10; else only to choose what gets games. "0.01 = 5 Elo" stands if 5 lies in the interval of b.
- **Weightings** (one is chosen on half X by likelihood of the pairs' Elo, tested on half Y): equal; by 4p(1−p) of the position (level ones count more); errors above 2 hundredths only; errors capped at 10;
  mean of both judges; S's own win/draw/loss expectation; game stage quarters weighted by a fit with one free number.
- **Controls.** The same engine with −1/0/+1 centipawn on every net value (two seeds) must give zero; 50, 100, 150 and 200 thousand nodes must give a rising curve.
- **Power, before the pilot.** 1.5 times the nodes gave 0.119 ± 0.036 (standard error) on 1,749 positions: about 1.5 hundredths of spread a position. At 6,000 positions a pair's standard error
  would be 0.02, or 10 Elo at the old factor: one pair resolves about 20 Elo, 38 pairs fix the factor to about 10% and scatter beyond chance down to about 5. A pilot of 500 positions sets number and judge budget.

## Pilot, 500 positions (29 Dec, 14:20 UTC), and what it decided

- Spread of a pair's gain: 2.6 hundredths a position, not 1.5, because whole games hold more large errors than the studies' early positions. 0.35% of positions carry half of it.
- Nearly all of that is chance in the searches at 100,000 nodes: a judge with 300,000 nodes gives the same spread as one with 1M (gains correlate 0.87 for main, 0.91 for Stockfish), so nodes go into positions.
- **Main run: all 10,000 positions,** main at 1M nodes as in the studies, Stockfish at 300,000, the old net at 1M on the arms main, prev, n-rel512c, n-as1, c93. One pair's standard error will be about 0.026.
- The bases fdd, 018, d14 and 6e2 play exactly like c93 (same moves and scores at all 500 positions), so they are not run again.
- More nodes, against 100,000: 50,000 -0.086, 150,000 +0.180, 200,000 +0.297. Disturbed twins +0.048 and -0.005, both within ±0.2. The pilot's 500 positions stay in the main set; no rule was changed after it.
- **The fit, corrected on the pilot and before the main run** (15:00 UTC). As first written it treats the noisy gain as the known side and pulls the factor towards zero. Now: gain = a × (true Elo + own scatter t) + chance,
  true Elo shrunk by the match's error, b = 0.01/a. On made-up data with 1/20 of the pilot's variance it returns b = 3 and 5 and scatters of 0 to 20 as put in (`simfit.py`; 25 trials each). Bars unchanged. Weightings are compared by the likelihood of the Elos given the gains.
