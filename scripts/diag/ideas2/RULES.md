ideas2 pass rules, written 22 Dec 09:40 UTC before any measurement
Sample: 400 positions from games (fresh engine state, Hash 256, 1 thread, 500k nodes). Odd index = choose settings, even index = judge.
All savings are "nodes inside qualifying subtrees", nested ones counted once (interval union), as a share of all nodes.

T1 Per-position ProbCut margins / near-depth table bounds (A3).
 Event: null-window node, not singular verification, table entry too shallow by k = 1..4 plies, but its bound already clears
 the window by gap g (lower >= beta: fail high; upper <= alpha: fail low). Truth = what the full node returns.
 (a) One margin per side and k: PASS if on the judging half it saves >= 4% of nodes at <= 2% wrong verdicts (2% ~ what razoring errs).
 (b) Class margins (improving/cut node/material/table-static gap): PASS if they save >= 1.3x what (a) saves at the same error.
 If (a) fails, (b) is dead too unless (b) itself clears 4%.
T2 Table cutoffs before the move loop (one-ply lookahead: a child already proven good enough). Sound, so no error test.
 PASS if >= 3% of nodes saved at a minimum depth where extra child lookups are <= 10% of nodes. 3% nodes ~ 3 Elo at 76/doubling.
T3 History penalty scaled by how deep the failed quiet was really searched. Built as a tunable, run in the real search, 400 positions.
 Controls: main; uniform penalty with the same mean size. PASS if, versus BOTH, the share of quiet-cut nodes cut by the FIRST quiet
 rises by >= 0.5 points (paired by position, 95% interval above 0). Otherwise dead as a stand-alone; tunable handed over.
T4 (free) state inputs: castling rights / capturable e.p. PASS to a training arm only if >= 2% of game positions differ from what the
 pieces already say (king and rook at home but right lost, or a capturable e.p. pawn).
--- added 10:10 UTC, after T1/T2 samples, before any game
T1 (a) passes by the letter, but the rule was too lax: at gap 0 it only says "trust a shallower search". Setting carried forward: k<=4, gap 100 (8.4% saved, 0.2% wrong).
T1 (b) class margins 1.27x (fail high), 1.13x (fail low): below 1.3x, dead.
T2 passes at min depth 12 (4.6%, 6.6% lookups). Setting carried: min depth 8 (8.1%, 48% lookups) IF timing on the desktop shows < 0.5% cost, else 12.
Games: each switch vs the same binary, 100k fixed nodes, UHO, ~2,500 games. NOMINATE for a timed test at >= +6; 0 to +6 = switch handed to the combined match; < 0 = dead.
--- added 11:58 UTC, before any game: third arm near1 (k=1, gap 0) = "disguised reduction" control. near100 is only nominated if it also beats near1's
point estimate; if near1 does as well, the gain is a depth reduction and belongs to the LMR/SPSA work, not here.
--- added 12:06 UTC, sizing rules for the net/data ideas, before reading any label
L1 deeper labels: on training games only. Learnable part of (20k - 5k) label difference, in expected-score units, by out-of-fold prediction from
 piece placement, static eval and phase. Ceiling in loss = lambda^2 (0.25) x variance of the predictable part. Worth a GPU arm only if >= 0.00003.
L2 data selection: mean squared (static - 5k search) in expected-score units on positions the search really evaluates vs on training positions (own and T80),
 raw and after matching on phase x |eval|. Worth an arm only if the search positions are >= 1.3x worse after matching.
L3 heads by material: belongs to ne-heads (running); sized from its records only.
--- 12:45 UTC: L2 raw ratio is 10.7 / 2.7, but search positions include hanging pieces and checks that no eval should see (qsearch resolves them).
Control fixed now: keep only positions that would survive the training filter (not in check, best move of the 5k search neither capture nor promotion)
and |5k score| < 600, matched on phase x |score|. The 1.3x bar applies to THAT ratio.
--- 15:25 UTC, CI run 51066943809, 100k nodes: near100 -10.6 [-16.8,-4.5] (3,660), near1 control -9.6 [-15.6,-3.6] (3,894), child8 -0.9 [-8.6,+6.8] (2,316). All dead by the rule.
