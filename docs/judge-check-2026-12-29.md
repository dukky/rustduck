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
- **The fit, corrected on the pilot and before the main run** (14:21 UTC). As first written it treats the noisy gain as the known side and pulls the factor towards zero. Now: gain = a × (true Elo + own scatter t) + chance,
  true Elo shrunk by the match's error, b = 0.01/a. On made-up data with 1/20 of the pilot's variance it returns b = 3 and 5 and scatters of 0 to 20 as put in (`simfit.py`; 25 trials each). Bars unchanged. Weightings are compared by the likelihood of the Elos given the gains.

# Results (29 December, 19:50 UTC)

**The measure points the right way but is far too coarse, and its factor was too small.** 0.01 hundredths of a point a move is worth **7.7 Elo [6.3, 10.0]** in fixed-node games, not 5.
At 4,250 positions one comparison is only good to about ±56 Elo. The bar for closing ideas (scatter beyond chance at most 5 Elo) is not shown to be met: best estimate 0, but up to 10 fits.

**The set is 4,250 positions (1,063 lines), not the planned 10,000.** At 18:46 UTC the job was suspended on the server and its OpenBench worker was started; I did not resume it. The cut did not depend on results.
The old net's judgements on positions 500 to 4,249 were made on the laptop, only for the two pairs that need them.

## Sign and size

| | |
|---|---|
| Right sign, pairs beyond 5 Elo | 20 of 24 |
| ... 5 to 15 Elo | 7 of 11: a coin toss, as the chance error demands |
| ... beyond 15 Elo | 13 of 13 |
| Gain clear of zero | 7 pairs, all with the right sign |
| Factor, all 38 pairs | 7.7 [6.3, 10.0]; own scatter 0 [0, 10] Elo |
| Factor, pairs within ±60 Elo | 8.3 [5.6, 12.5]; own scatter 0 [0, 14] |
| Correlation of gain and Elo | 0.83; chance alone would allow about 0.78 |

| Family | its own factor | factor of all the others |
|---|---|---|
| pruning (5) | 7.7 [4.2, 25] | 8.3 [6.3, 11.1] |
| reductions (10) | 7.7 [3.8, 50] | 7.7 [5.9, 10.0] |
| extensions (2) | cannot say, 4.5 or more | 7.7 [6.3, 10.0] |
| tables: history, correction, hash (3) | 8.3 [3.0, 50] | 7.1 [5.9, 10.0] |
| nets, small differences (10) | 9.1, 2.2 or more | 7.7 [6.3, 11.1] |
| nets, large differences (8) | 5.3 [4.0, 8.3] | 10.0 [6.7, 16.7] |

No family is shown to differ. The large net differences come nearest: the factor from the other families forecasts them 34 Elo too high on average. Nets with attack inputs gain more on the measure than in games
(5.3 [3.4, 9.1] against 9.1 [6.7, 14.3]), with Stockfish as judge too (5.3 against 7.7), but the intervals overlap.

## Controls
- Disturbed twins against the plain engine: -0.019 [-0.092, +0.053] and -0.053 [-0.112, +0.004]; one against the other +0.033 [-0.035, +0.102]. Zero, as it must be. They choose another move in 24% of positions, about as many as a real change does.
- Nodes against 100,000: 50,000 -0.218 [-0.290, -0.152]; 150,000 +0.069 [+0.029, +0.108]; 200,000 +0.138 [+0.087, +0.194]. Rising.

## Judges
- Main and Stockfish agree: factor 7.7 and 7.1 [5.9, 9.1].
- **A judge does favour its own net, mildly.** Main against the net before: +0.143 judged by main, +0.092 by the old net, +0.105 by Stockfish; main less old +0.051 [+0.002, +0.100]. In a pair of small nets with the same kind of inputs the difference is
  +0.027 [-0.026, +0.075]. All judges get the sign right. When two nets are compared, the outside judge is the one to use.
- A judge with 300,000 nodes is as good as one with 1M (pilot).

## Kinds of position
| | factor |
|---|---|
| first quarter of the game | 7.1 [5.0, 11.1] |
| second | 6.3 [4.5, 11.1] |
| third | 10.0 [5.9, 25] |
| last | 25 [12.5, 100]: moves differ in value there, but hardly in games |
| first 24 plies (as in the studies) | 7.1 [5.0, 11.1]; 5 is only just possible |
| level, 0.3 to 0.7 | 8.3 [6.3, 11.1] |

Weightings: on half X the mean of both judges was best (log likelihood 11.9 against 10.6 for equal weights); on half Y it was not (10.2 against 10.4). **No weighting is adopted.** Stockfish's own win/draw/loss figure was not tested: a fault in my script kept the option from reaching it.
Only the 100,000-node budget was tested. One outside point: eight threads against one at 500,000 nodes, 0.155 a move and -77 Elo, gives 5.0 with a wide error, so the factor may be smaller at longer thinking.

## What it can see, and what it costs
- Chance error of one comparison, 95%, at factor 7.7: ±56 Elo with 4,250 positions, about ±37 with 10,000, ±18 with 40,000. **±10 Elo needs about 130,000 positions.**
- Games are cheaper. ±10 Elo at 100,000 nodes takes about 1,440 games, or 18 billion nodes. The measure needs about 95 billion, or 47 billion with a 300,000-node judge.
- Its own interval must be read with the factor: hundredths × 770. Early positions scatter a little less (about 88,000 positions for ±10).

**Use it**
- **to close an idea:** only when the upper end of its interval × 770 lies below the gain that would matter; in practice for harm of 50 Elo or more, or for ceilings meant to be worth 60 or more;
- **to rank:** only candidates that lie more than about 50 Elo apart, at a few thousand positions;
- **for things that cannot play games** (perfect answers for free, eight threads at a fixed count of nodes): yes, with the interval stated in Elo;
- **otherwise play fixed-node games.**

## Closing decisions of 28 and 29 December
Gain a move turned into Elo with 7.7; the interval is the study's own, without the error of the factor (a further -20% to +30%). "Open" means that a gain of 20 Elo or more is not excluded, not that one is likely.

| Study | Elo | Verdict |
|---|---|---|
| Best-first minimax | -72 [-130, -13] | stands |
| Value of information, over 100 positions | -268 [-358, -178] | stands |
| Value of information, about 8 positions | -25 [-82, +33] | open |
| One fitted verdict a node | -277 [-408, -154] | stands |
| Free moves: the perfect plan | +30 [-38, +105] and +54 [-13, +123] | **open:** the bar it "missed" lies inside both intervals |
| Free moves: plans really found | +5 [-47, +61] | open; nothing shown |
| Moves hard to answer | against ourselves +9 [-10, +31]; release 1.0 -12 [-32, +9] | stands against its bar of 0.10 (77 Elo); 10 to 30 against ourselves not excluded |
| Playing the surer move (spread) | -16 [-35, -1] | stands |
| Stopping by spreads | a ratio of nodes, 1.51 [1.19, 1.99] | stands, no factor in it |
| Conspiracy numbers as chooser | -58 [-167, +52] | this figure decides nothing; the forecast test (AUC) closed it and stands |
| Conspiracy numbers for stopping | -40 [-95, +12] | stands for gains above 12 |
| Threads: deepest thread's move | +22 [+2, +42], best of about ten | **not closed: worth its 1,500 games** |
| Threads: busy moves put off | -53 [-102, -5] | stands |
| Threads: refuting the other root moves | -38 [-80, +2] | stands |
| Threads: stop finished nodes; with deepest | +12 [-24, +50]; +12 [-15, +39] | open |
| Threads: root order, one depth, first moves, busy reduced, shared history | -15 to +5, upper ends +27 to +50 | open |
| Shared tree (29 Dec) | -34 [-72, +3] at 110 ms; -34 [-79, +13] at 500 ms | no gain above 3 or 13; 20 excluded |
| Fitted stopping on the clock | -5.2 [-15.1, +4.0], -8.0 [-17.5, +1.5] | stands: it sums the losses of whole games with 7 Elo a hundredth. Read with this factor, about 1.8 times as large; the sign does not change |
| Rule search, 24 rules by hand | sorted out by this measure on 3,766 positions | open for gains under about 60 Elo; the hidden-rule verdict rests on games and stands |

Not touched, because they rest on something else: search statistics and the net's inner numbers, briefing, similar positions, fortress (static error, explained share or ladder games), teacher (its error gate), late tilt (games).
The conversion for the thread rows is the 100,000-node one; at 5.0 the figures shrink by a third.

## Limits
- Tables are empty at every move; in games they are warm.
- Many Elo figures of search parts are themselves ±12. Pairs share arms (15 with one base, 10 with one net); the covariance is in the fit.
- The bars' second half, "no family differs by more than a third", cannot be decided with this many positions.
- To finish the planned set, run `main.sh` in `~/judge1229` on the server again; it skips finished blocks. About 5 hours for ±37 instead of ±56 Elo a pair. I would not: the reading would not change.

## All pairs (gain in hundredths of a point a move, ± 95%)

| OpenBench | change v base | Elo | judged by main | judged by Stockfish |
|---|---|---|---|---|
| 124 | c93-rfp v c93 | -83.8 ±11.2 | -0.130 ±0.074 | -0.142 ±0.070 |
| 122 | c93-null v c93 | -30.7 ±12.2 | -0.007 ±0.071 | +0.004 ±0.069 |
| 95 | fdd-m70 v fdd | -9.0 ±12.5 | -0.049 ±0.069 | -0.044 ±0.069 |
| 132 | c93-probcut v c93 | -8.2 ±12.0 | -0.052 ±0.060 | -0.036 ±0.060 |
| 98 | fdd-m70r85 v fdd | -4.1 ±11.6 | -0.049 ±0.069 | -0.050 ±0.066 |
| 123 | c93-lmr v c93 | -52.7 ±15.8 | -0.076 ±0.074 | -0.095 ±0.074 |
| 128 | c93-iir v c93 | -11.0 ±11.6 | -0.024 ±0.071 | -0.039 ±0.073 |
| 82 | 467-own v 467-other | -6.9 ±7.5 | +0.031 ±0.072 | +0.031 ±0.076 |
| 129 | c93-lmrcut v c93 | -4.9 ±11.9 | -0.037 ±0.072 | -0.042 ±0.072 |
| 155 | 476 v 83d | -4.8 ±5.8 | -0.013 ±0.066 | -0.015 ±0.069 |
| 134 | a82 v d14 | -1.1 ±5.7 | +0.010 ±0.062 | +0.019 ±0.063 |
| 138 | 2d5-quick v 2d5 | +0.7 ±5.8 | +0.030 ±0.060 | +0.023 ±0.064 |
| 153 | 83d v e56 | +1.4 ±5.8 | +0.043 ±0.067 | +0.044 ±0.068 |
| 136 | 2d5-slow v 2d5 | +2.4 ±5.8 | -0.039 ±0.074 | -0.044 ±0.076 |
| 130 | c93-lmrhist v c93 | +5.2 ±11.8 | -0.017 ±0.060 | -0.020 ±0.067 |
| 127 | c93-sing v c93 | -40.9 ±11.9 | -0.019 ±0.065 | +0.027 ±0.068 |
| 113 | 018-nochk v 018 | -1.4 ±13.4 | -0.015 ±0.060 | +0.017 ±0.060 |
| 133 | c93-hist v c93 | -65.4 ±12.3 | -0.099 ±0.076 | -0.108 ±0.076 |
| 131 | c93-corr v c93 | -37.9 ±11.8 | -0.023 ±0.073 | -0.041 ±0.070 |
| 137 | 2d5-ttcred v 2d5 | +1.9 ±5.7 | -0.076 ±0.066 | -0.063 ±0.069 |
| 205 | n-h1024 v n-rel512c | -7.6 ±5.9 | -0.061 ±0.073 | -0.044 ±0.077 |
| 170 | n-own25 v n-as1 | -4.3 ±6.0 | +0.007 ±0.070 | +0.005 ±0.076 |
| 173 | n-newer v n-as1 | -3.5 ±6.0 | +0.022 ±0.073 | +0.004 ±0.076 |
| 168 | n-lc0 v n-as1 | -1.7 ±6.0 | -0.001 ±0.082 | -0.002 ±0.085 |
| 171 | n-own60 v n-as1 | -0.8 ±6.1 | +0.060 ±0.075 | +0.062 ±0.075 |
| 93 | 2a4-cont v 2a4-exp | +4.0 ±4.1 | -0.042 ±0.071 | -0.017 ±0.069 |
| 62 | n-q4 v n-ctl | +6.1 ±6.2 | -0.006 ±0.073 | +0.010 ±0.072 |
| 159 | n-mix v n-as1 | +6.4 ±6.1 | +0.035 ±0.080 | +0.039 ±0.073 |
| 203 | n-alone v n-as1 | +7.0 ±6.0 | +0.040 ±0.079 | +0.032 ±0.079 |
| 75 | n-as1 v n-ctl | +7.7 ±6.2 | -0.028 ±0.079 | -0.029 ±0.075 |
| 91 | g18 v h1536 | -43.8 ±6.1 | -0.065 ±0.076 | -0.051 ±0.083 |
| 120 | kb64 v 6e2 | +6.1 ±3.8 | +0.027 ±0.071 | +0.008 ±0.074 |
| 88 | 2a4 v v10 | +21.0 ±6.2 | +0.012 ±0.081 | +0.046 ±0.084 |
| 175 | n-wide v n-as1 | +23.8 ±6.0 | +0.084 ±0.072 | +0.047 ±0.077 |
| 92 | 2a4-exp v 2a4-ctl | +33.4 ±6.1 | +0.037 ±0.083 | +0.053 ±0.082 |
| 214 | main v prev | +56.2 ±6.1 | +0.143 ±0.076 | +0.105 ±0.080 |
| 185 | n-rel256c v n-as1 | +66.3 ±6.0 | +0.118 ±0.082 | +0.121 ±0.079 |
| 186 | n-rel512c v n-as1 | +75.8 ±6.3 | +0.151 ±0.086 | +0.160 ±0.086 |
