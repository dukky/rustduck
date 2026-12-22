# Blind search audit, 22 Dec 2026

Written before reading plan.md, older docs or branches. Base 35b8b312. Counts: branch `search-audit-diag-1222`, 400 consecutive searches
(40 UHO openings x 10 plies, 60k nodes, Hash 16) unless "clock" (960 searches, 12 x 80 plies at 5+0.05, laptop, slowed by the counters).
Lines are in `src/search.rs` unless noted. Order = expected Elo. A count shows a rule misfires; it does not show Elo.

1. **LMR child-eval term compares two different scales** (line 2532). `-eval_cache.eval(child)` is the raw net value: no 50-move scaling, no correction history. `alpha` comes from
   scaled, corrected evals. The child's own static eval is +9 cp above raw on average (|16|), clock run +20 (|30|). The decision changes on 3.5% of
   LMR quiets (clock 7.8%), against a firing rate of only 6.7% (12.0%). Reduced moves that beat alpha: raw fires alone 1.3% (248k moves), corrected fires alone
   5.0% (24k), both 7.9%, neither 0.06%. So nearly half of the one-ply reprieves go to the wrong moves. Fix: apply `scale_static_eval` and `corr.apply` to the child.
2. **Correction history learns less from fail-lows than from fail-highs** (line 250). "Best move is a capture: skip" is applied to Upper bounds too, where the best move is only the
   highest of the failed ones (the TT store drops it for that reason). 31% of fail-lows are skipped by it. The mean correction is +8.3 cp for the side to move (clock +17.4),
   i.e. both sides at once. At exact nodes the corrected eval is 4.0 cp too high. Fix: skip on captures only when the bound is not Upper. Trial: mean +7.0, |residual| at exact nodes 16.6 -> 15.3.
3. **`improving` is false whenever we were in check two plies ago** (line 1962). 4.0% of nodes (clock 8.0%); 89% (85%) of them do improve on ply - 4, against a 77% (70%) base rate, so the default
   is the wrong guess: full RFP margin and +192/1024 LMR. Fix: compare with ply - 4 when ply - 2 has no eval.
4. **A shallow store overwrites deep entries of the previous search** (tt.rs line 297). Same position + older age = always replaced: 2.4% of same-key stores lose 6.0 plies on average
   (41k in 400 searches). Fix: apply the 4-ply slack to age distance 1 as well, refreshing the age.
5. **Quiescence evasions are ordered without continuation history** (line 2834). `prev_move` is known but the picker gets `None`; 4.7% of qsearch pickers. Fix: pass `prev_move`.
6. **ProbCut is blocked by Lower bounds** (line 2083). `score < probcut_beta` proves nothing for a Lower bound, yet 73% of the blocks come from one. But trying them cuts in only 3% of those nodes
   (56k more captures tried, 7k cuts), so the wrong-looking rule is a fair heuristic. Low value.
7. **Capture history is nearly invisible among winning captures** (line 864). It is divided by 8 for a scale of 16 per cp, but winning captures use 1024 per cp: the bound is worth 2 cp of SEE, not the
   128 cp the comment says. It still changes 14% of first picks (as a tie-break). Weight x64: 21%; rank of the cutting capture 0.113 -> 0.142 (biased towards the current order). Fix the comment first.
8. **`score.max(h)` is always `h`** (line 915). Ordinary quiets have h <= 0 and ch <= 0, so continuation history never orders them (49.9M of 49.9M). And 26% of "priority" quiets have h + ch < 0. Rank of the
   cutting move is not better by h + ch (5.0 against 4.4, biased the same way). A dead term, probably harmless.
9. **LMR is saturated at cut nodes** (line 2540). 79% of cut-node reductions are clamped at depth - 2, so history, check and child-eval terms do nothing there (21% over all nodes).
10. **LMR table rounded to whole plies, then the 1/1024 terms added and rounded again** (line 348). Mean error -0.05 ply, rms 0.29. Fix: keep the fraction in the table.
11. **A partial iteration's better move is dropped** (line 1327). After an abort the last completed move is played even if a later root move already beat alpha in the window: 1 of 15 aborted
    clock searches, 960 searches in all; 1.8% of `go nodes` searches. Fix: accept it when its score is above the window's alpha.
12. **Verification searches write killers and counter moves** (line 2655) for the real node's siblings, from cutoffs against singular beta: 6.6% of killer writes.
13. **Node-fraction time factor is not neutral** (line 22). The comment says f ~ 41% and a mean of 0.95x; measured f 76% and 0.74x, target 0.57x of soft at the stop. The overshoot brings time used to 0.97x, so only the comment is wrong.

Looked at and found sound: mate/ply adjustment, repetition and cycle floors, excluded-move stores, null-move key and child indices, check extension inside singular verification, stop handling, history credit (only
searched moves), aspiration widening (never short of the returned score except on mates, where 485 re-searches cost under 1 ms), IIR/TT depth agreement.
Not measured: helper threads (read only), Syzygy paths.

## Compared afterwards with plan.md, tried.py and the claims audit

| # | Known or tested before? |
|---|---|
| 1 | New. The term itself merged as `ext-child-eval-lmr-r2` (+2.2 [-2.3, +6.7]); no record of a corrected child eval. Built: `audit-childeval-1222` |
| 2 | New. `idea-corr-pair-1222` changes the keys, not this rule. Built: `audit-corrupper-1222` |
| 3 | Tested in this form, twice H0: `feat-improving-ply4` -1.1 [-5.9, +3.7], `retest-improving-ply4-smoothed` +0.9 [-2.0, +3.9]. Closed |
| 4 | Same-key slack values 2, 4, 6 were tested (no difference); exempting older searches from the slack was not. Built: `audit-ttage-1222` |
| 5 | New in this form. Nearby `feat-qs-evasion-prune` and `revisit-qs-caphist` were H0 |
| 6 | Nearby `search-probcut-tt-capture` -2.1 [-6.5, +2.3], H0; own count says low value |
| 7 | No record found. Nearby capture-history changes gave between -2.7 and +4.6 |
| 8 | Tested in exactly this form: `quiet-cont-neg` -1.1 [-5.5, +3.3], H0. Closed |
| 9, 10 | No record found; `LmrTableBase` was tuned in the rounded form |
| 11 | Known: `search-behind-partial-r` +12.9 +-7.0 at 50k nodes, -3.3 [-9.3, +2.7] at LTC. Closed |
| 12 | No record found; nearby `killer-reset-per-parent` -0.4, H0 |
| 13 | Only a comment; a time-management SPSA (`tm-spsa-1221`) is open; whether it covers these constants was not checked |
