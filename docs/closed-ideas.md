# Closed ideas

One line per idea that was tried and closed or parked, collected from `plan.md` as it stood on 27 December 2026. **A97 = line 97 of
[`archive/plan-full-2026-12-27.md`](archive/plan-full-2026-12-27.md)**, where the full story is. Older kills (before 13 December) are in
[`archive/plan-log-2026-12-12.md`](archive/plan-log-2026-12-12.md) and `scripts/tried.py`. Some claims were judged again in the
[claims audit](claims-audit-2026-12-22.md).

Elo is candidate minus base with a 95% interval. LTC = 60+0.6, STC = 10+0.1, "100k" = fixed nodes a move, OB = OpenBench test.
**Words:** *closed* = no further work without a new reason; *rejected* = a gate or sensitive test was clearly not good enough;
*parked* = the next step was not worth its cost; *open question* = the test could not tell.
**General rule:** a retest needs a stated new reason (new net, repaired bug, new signal); the earlier result goes into the commit message.
"–" under Reopen means only that rule applies.

## Search: large changes

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Share the search by a learned probability instead of depth, reductions and pruning (`budget-search-1226`) | all rules replaced −47.9 [−60.1, −35.7] (100k); only sparing the surest late moves −2.2 [−8.8, +4.4]; choosing what to prune −17.9 [−24.7, −11.1] | 26 Dec | closed in all three forms; not with a better model or more data | 85 |
| Second big bet: about 30 arms on how reduced moves come back (`bigbet-1226`) | free perfect information +94 [+79, +110]; reductions only +63, big misses only +46; every real change level or lost (footprints −87, early hash cuts −17 and −19, one ply less reduction −10, forecasting big misses +8 [−6, +22] with a free signal) | 26 Dec | closed; only a forecast that catches 60% of misses of 50 cp or more at 5% extra nodes, shown before games | 86 |
| Learned search control, tiny nets for reductions, pruning, clock | policy scorer cost 4-7% speed, safety rule 1.7% precision, clock net +2.8% against a 10% bar, uncertainty weak (correlation 0.3) | 11-12 Dec | parked until after 1.1 (that has passed: see plan section 5) | 1083-1105, 1331 |
| Models inside the engine as front-end filters | every one lost to the main net plus hand rules | 12 Dec | closed; a signal the main net cannot give | 1331 |
| Uncertainty of the evaluation scaling margins: heads, net signals, cheap features | +0.7 [−5.8, +7.1], −0.3 [−6.8, +6.1], +0.1 [−6.5, +6.7], cheap features +3.0 [−3.5, +9.5] (OB 36, 38, 39, 43; 200k) | 22 Dec | no gain above about +7 each; cheap features could get one timed screen | 728, 21 |
| Correct the evaluation from the running search during a game (`net-online-ob-1224`) | −10.4 [−17.2, −3.7], LTC (OB 160); labels from one game searched on the GPU −3.5 [−24, +17] | 25 Dec | closed | 74 |
| Move ordering by a policy net (`policy-prior-1223`, `policy-order-v0`) | perfect order at root and main line saves 18.7% [16.1, 21.3] of nodes; the real net nothing (−0.1% [−3.3, +3.0]) | 23 Dec | closed; not tested: games, or ranking the whole list | 35, 1093 |
| Move ordering by reweighting our own tables; two-ply table for ordering | first-move cut rate moved under 0.7 points, 4-10% more nodes | 17 Dec | closed; only new information can help | 269, 932, 1298 |
| Order by node type, first-move cut rates | measured 22 Dec: 81% at depth 1 to 98% at 13+ at expected cut nodes | 22 Dec | closed as a programme | 268 |
| Clean-sheet redesign of node loop and speed (`sp-blind`) | no route to 1.5x; skipping late quiets by learned effect −35 and −60 at 25k | 22 Dec | closed | 635 |
| Node loop: exchange on demand, cutoffs from children before the loop, recapture-only deep quiescence | +4.2% cycles for the first; none believable above 5% | 22 Dec | closed; a fully staged picker and a separate quiescence path were not built | 636 |

## Search: reductions, pruning, extensions

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Reduction signals from evaluation margins (`lmr-margins-1224`) | +1.3 [−3.0, +5.7], 6,000 games LTC (OB 154); with the child's hash entry (`lmr-entry-1224`) −4.8 [−10.6, +1.1] | 25 Dec | closed | 73, 120 |
| Skip late quiets whose hash entry says they fail (`skip-child-entry-1224`) | −11.7 [−16.3, −7.1] STC (OB 157), although 9% fewer nodes | 24 Dec | closed | 121 |
| Reductions in 1/1024 ply, `improving` made to work (`lmr-fine-1223`) | −1.1 [−6.8, +4.6] at 100k (OB 134) | 24 Dec | level; went in with the joint tune | 65 |
| Credit for table cutoffs, less or more reduction after refutations (`flow-1224`) | +1.9, +2.4, +0.7, each ±5.8 at 100k (OB 136-138) | 24 Dec | closed | 66 |
| Adaptive reductions from the re-search rate (`search-adaptlmr-r1`, `ideas-lmradapt-blind-v1`, `ideas-e1-*`) | −4.6 [−12.6, +3.4] STC (OB 46); +2.3 [−3.8, +8.3] at 200k | 22 Dec | rejected; a new signal that adds to today's inputs; its four values are on the tune list | 286, 271, 728 |
| Asymmetric reductions, more on our own moves (`asym-lmr`) | −6.9 [−14.4, +0.6] at 100k (OB 82; 81 void) | 24 Dec | stopped; the reverse is on the tune list | 128 |
| One ply less for late quiet evasions (`idea-evasion-lmr-1222-r2`) | screen +4.5, gate −0.6 [−4.8, +3.7] LTC | 24 Dec | rejected | 114 |
| Quiet pruning judged by the reduced depth | same misses at shallow depth, 1.6 to 1.85 times as many from depth 9 | 25 Dec | closed without games | 103 |
| Late all-node reduction (`lmr-all-late-8`, `-4`) | −15.9 [−26.1, −5.7] and −15.6 [−26.5, −4.8] LTC | 18 Dec | closed; only conditioned forms with a quality measure | 1291 |
| Earlier reductions (`lmr-cut-early`, `lmr-all-early`) | more nodes to depth 16 | 18 Dec | closed | 1289, 1293 |
| `lmr-cutoffs-1024` | −12.0 [−21.5, −2.5] at 25k | 19 Dec | closed | 1290 |
| Reducing captures (`lmr-captures`, `-bad`, `feat-lmr-*`, `caphist-capture-lmr-r5`, tune) | −3.3, −4.7, −2.7; the tune turned it down (five times no) | 18 Dec | closed | 1283 |
| More reduction when the hash move is a capture (`ttcapture-lmr`, `lmr-ttcap-1024`) | +3.3 capped, retest −3.9; +1.2 [−7.8, +10.2] at 25k | 19 Dec | closed | 1290 |
| Root reductions (`lmr-root-close`, `lmr-root-pv`), root margin of 30 cp | −4.28 [−8.71, +0.16]; −0.80 [−3.45, +1.86] | 14-15 Dec | closed; no further margin sweep | 1189, 1195 |
| Retry close reduced moves (`lmr-close-retry`), scout first (upfront variant) | −2.73 [−6.56, +1.09]; none on 48 roots | 21 Dec | rejected; parked | 780, 800 |
| Re-search deeper or shallower (`research-steer-50-10`, `-deeper-50`, `-shallower-10`) | −3.6 [−8.2, +1.1]; −3.5 [−7.9, +0.9]; −2.2 [−7.5, +3.2] LTC | 19-20 Dec | both halves rejected; depth-scaled margins by a short tune remain untested | 1290, 894, 780 |
| Hindsight depth (`hindsight-150`) | −2.3 [−7.9, +3.2] STC, one untuned setting | 19 Dec | closed, no fault found | 1290, 175 |
| Reduction calibration by replaying single reductions | rated two known losers as good | 22 Dec | closed as a method | 287 |
| Deeper move-count pruning (`lmp-deeper`, `-r`, `lmp-deep-8`, `lmp-depth-scaled`) | +1.84 [+0.30, +3.38] STC (52,416 games), then −0.95 [−4.92, +3.02] LTC | 18 Dec | closed | 949, 1189 |
| Futility off or depth 3 or 5 | −18.8 ±7.6, −10.1 ±7.9, −2.3 ±7.8 | 17 Dec | closed | 937 |
| Reverse futility margin by node type (`prune-rfpnode-1223`) | −1.1 [−6.8, +4.7] STC (OB 115) | 23 Dec | rejected | 70 |
| All margins and reductions scaled together, 11 settings (OB 94-112) | none better at 100k | 23 Dec | closed | 70 |
| Tighter margins on a full board (`MarginFullPct` −8) | −2.8 [−6.8, +1.3] at 10k (OB 163) | 26 Dec | no more full-board terms | 107 |
| Halved reverse futility margins at depth 3 to 7 | −13.1 [−21.4, −4.8] | 26 Dec | closed | 108 |
| One risk number per node; clock share from expected game length; rounding remainder handed to the child | 3.8% more pruned (needed 8%); 1% of the clock (needed a third); −0.9 [−7.6, +5.7] at 100k | 26 Dec | closed | 108 |
| Refitted cheap margins (`revisit-cheap-margins`) | −1.2 ±8.8 at 100k, 2-3% slower | 22 Dec | parked; a table that adds what the net and correction history lack | 691 |
| Lazy evaluation after quiet moves (`lazy-eval`) | −10.5 [−21.1, +0.2] STC (OB 47), 6% faster | 22 Dec | rejected; one retry at 75-100 cp allowed, but it is not clearly above its 2% bar | 262, 633, 175 |
| Accept a table bound that is up to four plies too shallow (`search-near-table-cut-r1`) | −10.6 [−16.8, −4.5] at 100k | 22 Dec | rejected | 694 |
| Cut through a child's table entry (`search-child-tt-cut-r1`) | −0.9 [−8.6, +6.8] at 100k | 22 Dec | dead by its rule; up to +7 not excluded | 696 |
| Reduce more once the first moves of an expected cut node have failed (`cut-fail-1024`) and its guarded form (OB 11) | −11.3 [−20.0, −2.6] LTC; guard −0.2 [−9.1, +8.7] | 21 Dec | rejected; parked | 462 |
| Null move: at expected all-nodes (`nmp-allnode`) | +0.41 [−3.26, +4.08] LTC | 15 Dec | rejected | 1189 |
| Null move reduction by margin (`nmp-gap-200`) | +1.05 [−1.45, +3.55], 20,160 games STC | 19 Dec | rejected | 1290 |
| Null move verification (`nmp-verify`, `revisit-nmp-verify`) | overturns 0.2-0.3% of cutoffs, no missed zugzwang found, 3-4% more nodes in endings | 22 Dec | closed without games | 657 |
| Shallower retry after a failed null move (`nmp-retry-shallow`) | no better than a random cut of the same size | 22 Dec | closed | 273 |
| Two histories plus null move by margin (`stack-1222-r2`) | −1.4 [−6.0, +3.2] LTC | 23 Dec | rejected; no retry without a new reason | 142 |
| Several depth and margin pairs in ProbCut (`mpc-*`) | +1.8, −4.0, −8.8 at 200k | 17 Dec | closed; branch kept for a tune | 955 |
| ProbCut: table capture (`search-probcut-tt-capture`), shallower check (`probcut-r4`), more reduction with depth, margin by position class | −2.1 [−6.5, +2.3] STC; −0.9 ±8.8; no saving; dead offline | 19-22 Dec | closed | 801, 1290, 275, 697 |
| Quiescence: delta pruning in evaluation units (`qs-delta-eval`) | −2.6 [−5.95, +0.74] | 13 Dec | rejected | 1234 |
| Quiescence: quiet checks (`redo-qs-checks-1223`), a 2-pawn allowance, contact checks (`research/qs-contact-checks`) | −0.9 [−6.6, +4.9] STC (OB 119); −5.4 ±33; tiny tree effect, joined the rejected correctness stack | 21-23 Dec | closed | 71, 812, 1193 |
| Capture history for quiescence and ProbCut captures (`search-qs-caphist`, `revisit-qs-caphist`) | −0.8 [−9.1, +7.5] at 200k; −3.7 [−11.1, +3.8] STC (OB 48) | 22 Dec | closed | 693 |
| Reuse of singular verdicts (`se-reuse`, `se-reuse-g60`, `se-reuse-cut`) | −6.2 [−13.6, +1.2]; −3.9 [−9.4, +1.6] LTC; `-cut` +1.2 [−7.2, +9.6], held | 20 Dec | closed at long time control | 1290, 1223 |
| Repeated singular extensions limited (`search-se-repeat-cut`) | −7.2 [−18.7, +4.2], 960 games (OB 23) | 22 Dec | withdrawn, unfinished | 467, 626 |
| Cheaper singular verification as a package | verification is 9.8% of nodes at depth 17; one ply less saves nothing | 22 Dec | closed, no candidate | 282 |
| Rest of the singular ladder (`ladder-1225`, `-alt`) | −8.1 [−23.1, +6.9]; −9.3 [−24.7, +6.1] at 100k | 25 Dec | parked; two plies on the main line is on the tune list | 104 |
| No check extension for checks that lose material (`idea-safe-check-ext-1222`); none at all | −2.0 [−8.5, +4.4] STC (OB 66); −1.4 [−14.7, +12.0] (OB 113) | 23 Dec | closed | 144 |
| Fail-high reduction at calm expected cut nodes (`cpw-fail-high-reduction-1222-r2`) | failed, about 3,900 games (OB 72) | 23 Dec | closed | 145 |
| Safe passed-pawn pushes kept from pruning (`cpw-passer-push-1223`, `-2-`) | failed (OB 80); +1.1 [−4.1, +6.4] stopped (OB 84) | 24 Dec | closed; no verdict on the second | 129 |
| Threat move from a failed null move (`cpw-threat-move-1222`) | reaches 0.3% of nodes | 23 Dec | parked | 145 |
| Node type taken from the hash table (`nodetype-tt-1223`) | no better agreement than main (74.0%) | 23 Dec | closed | 157 |
| Aspiration: step from the bound (fail-soft); mate opened early (`aspiration-mate-window`) | 45, 94, 112 retries against 42, 90, 105; in the rejected correctness stack | 21 Dec | parked; the released fix is another one | 808, 1196 |
| Three retried rules in one on/off screen (`retune-1222`, OB 76) | no games | 24 Dec | stopped; 15,000 games if restarted, sees nothing below +4 | 172 |
| Evaluation-gap shadow rule; hint from a sibling's capture | 1.53% of nodes, misses 585 cutoffs; 174 of 12.6M nodes | 15 Dec | closed without games | 1194 |

## Search: histories and corrections

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Follow-up history (`redo-conthist-1223-r2`, `search-followup-hist`) | +0.6 [−3.7, +4.9] STC (OB 116); +1.2 [−2.8, +5.1] (OB 30) | 26 Dec | closed; not combined or retried | 71, 726 |
| Pawn history (`redo-pawnhist-1223-r2`, `history-tuned-1218`) | −14.5 [−27, −2] (OB 117); −0.5 [−4.4, +3.3] STC | 23 Dec | closed | 71, 1283 |
| Order quiet checks earlier (`redo-check-order-1223-r2`) | −30 [−47, −13] (OB 118) | 23 Dec | closed | 71 |
| Evaluation change and follow-up history (`search-evaldiff-hist`, `search-hist-stack`) | +0.8 [−5.6, +7.2]; +2.5 [−1.5, +6.5] STC, 8,002 games (OB 40) | 22 Dec | not nominated; the audit suggested one combined match, but parts have since failed again | 724, 732, 21 |
| Early quiets protected after a refuted null move | 0.0 ±30.6 | 21 Dec | parked | 816 |
| History penalty by depth of evidence | dead on diagnostics | 22 Dec | closed | 696 |
| Correction from the last two moves (`idea-corr-pair-1222`) | +0.9 [−2.8, +4.7] STC (OB 63), failed | 23 Dec | closed | 146 |
| Correction keyed on threatened pieces (`cpw-threat-corr-1223`); material band pair (`corr-band-32`) | failed (OB 79); −7.1 [−12.6, −1.5] STC | 19-23 Dec | closed | 145, 1290 |
| Reverse futility margin from history (`cpw-rfp-history-1222-r2`) | +1.0 [−2.9, +4.8] STC (OB 67) | 23 Dec | closed | 145 |
| Audit fixes: child evaluation on one scale, corrections learning from failed captures, shallow stores keeping deeper old entries (`audit-childeval`, `audit-corrupper`, `audit-ttage`) | failed (OB 69); +0.2 [−4.3, +4.8] (70); failed (71) | 23 Dec | closed | 145 |
| Improving from corrected static evaluations (`search-improving-static`) | −3.1 [−8.6, +2.4] STC | 21 Dec | rejected | 731, 824 |
| Start a search at the depth of the root's table entry (`tt-start-1`) | −2.47 [−6.18, +1.23] | 20 Dec | rejected | 775, 1290 |
| Linear history bonus (`history-bonus-linear`) | +0.2 at the cap | 5 Dec | rejected | 1391 |
| Three December merges kept against our own rule (`se-verify-offset2`, `search-coupling-history`, `tuned-stack-1`) | main is as good without them: `undo-three-1223` passed [−3, +1] LTC, +3.9 over 5,020 games | 23 Dec | removed from main | 173 |

## Clock, correctness, diagnosis

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Learned clock use (offline replays, with opponent's clock, with game history) | no model clearly better than the 25% rule | 21 Dec | closed; replays cannot see the value of time | 551-594, 752 |
| Clock tune in games (`tm-spsa-1221`, OB 26) | 3,060 of 24,000 games | 22 Dec | paused, never finished | 752, 724 |
| Skip the remaining root moves once the time target has passed and the old best move is best again (`idea-tm-root-stop-1222`); use the unfinished iteration (`search-behind-partial-r`) | failed (OB 64); −3.3 [−9.3, +2.7] LTC | 22 Dec, 6 Dec | closed | 144, 447 |
| Opponent-clock rule at 40 moves in 60 s (OB 22), data at 60 s against 30 s (OB 24) | no games | 21 Dec | withdrawn | 540, 724 |
| Low-clock caps for the Lichess bot (`bot-time-fix`) | cost strength | 12 Dec | redesign later (plan section 5) | 1259, 1402 |
| Repetition before the root (`fix-preroot-repetition-v2`, `fix-repetition-root-1220`, `corr-rep-1222-r2`) | +3.27 [−0.17, +6.70] capped; −2.6 [−7.4, +2.2]; 1.5% more nodes and no hidden mate in 25,220 searches | 22 Dec | closed | 714, 922, 1379 |
| Correctness bundles (`correctness-stack`, `correctness-1221`, `fix-endgame-correctness`, `fix-qs-stalemate-fast-r2`) | +1.16 [−2.32, +4.64]; −4.37 [−8.07, −0.66]; −0.77; −4.30 | 16-22 Dec | split since: the free part and the stalemate fix merged; why the old bundle lost is unknown | 711-718, 922, 951 |
| Late changes of mind (`research/late-switch`) | 0 of 32 preset tests passed; looks like chaos | 22 Dec | parked; rules of 5-10 Elo not excluded | 700 |
| Why Clover gains from more nodes, blind study (`se-blind`), seven suspects | not reproduced outside games | 22 Dec | closed | 704 |
| Trace of missed moves | not monotonic, no mechanism | 17 Dec | closed | 938 |
| Tunes without a signal: late quiets, tree shape, history, corrections round 2, margins after the experts net, post-1.0 | nothing above noise (post-1.0 was set up wrongly) | 16-19 Dec | constants have no large single slope; small joint gains cannot be seen | 915, 946, 1283, 1290 |
| Tune of deep-only values (`spsa-1226-deep`) | −9.5 [−16.5, −2.6] LTC, after a good tuning score | 26 Dec | closed, no retest | 106 |
| A GPU tune by itself (`spsa-gpu-1225`) | +1.2 [−2.5, +4.9] at 50k | 25 Dec | next only after a new net | 111 |
| Tuned stacks 2, 3a, 3b, 3c | −3.7; −6.3 [−11.2, −1.4]; +0.1 [−3.4, +3.6]; −2.6 [−6.0, +0.8] | 12-13 Dec | rejected; 3a and 3b reverted on main | 1225, 1259, 956 |

## Speed with the same play

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Move choice and exchanges on busy boards (`speed11-search`) | −0.15 ±0.14% on Zen 5, 0 elsewhere | 27 Dec | closed | 90 |
| New kernels for net updates; fetching refresh rows earlier; more cache entries per king | none; 0 or 2-7% slower; at most 12% of refresh rows | 27 Dec | closed; what is left is the king layout of a new net | 91 |
| `speed7-rows-on-miss`, `speed7-losing-exchange-once` | slower; 0 | 24 Dec | closed | 119, 138 |
| Combining deferred net updates; padding-free refresh; material deltas, quiet fast path | 3.3-3.5% of passes; +0.1 and +0.3%; +0.4 and −0.6% | 20-21 Dec | parked; a profile showing refreshes across several chunks | 473, 795, 1383 |
| Mask handed to the first layer on AVX2 | +1.0% against +0.9% in the control | 21 Dec | parked; a quiet AVX2-only server | 476 |
| `speed-lmp-unscored-quiets`, exchange shortcut without recapture | no gain | 21 Dec | parked | 804 |
| `speed2-l1-pair16`, `late-prefetch`; 512-bit paired rows | rejected; left out | 22 Dec | closed | 618 |
| Prefetching whole net rows; branch rewrites; `opt-level = 2` | 2% faster on Zen 5, 3-5% slower on Broadwell | 22 Dec | closed | 712 |
| BOLT, branch-free move choice, heap on large pages | no gain | 22 Dec | closed | 665 |
| One net copy shared between processes (`speed-prof`) | slower for one engine, 4-5% better with six | 22 Dec | parked; only if tests run four or more engines a machine | 664, 1081 |
| `sp-loop-safe-quiets` | −0.55% instructions, cycles unresolved | 22 Dec | may join a later bundle after review | 636 |
| Reuse the parent's sums, skip zero second-layer inputs, prefetch first-layer weights | – | 22 Dec | closed | 687 |
| Cheaper final layers other than today's: half the active inputs, 24 wide | under 3% or lost 6.1 [1.4, 10.8] earlier | 22 Dec | parked (16 wide without a linear output was merged) | 666 |
| Narrower net, small second net (`sp-shape`) | no shape pays at equal time; 1,024 wide −21.3 [−27.0, −15.6] STC (OB 90) | 22-27 Dec | closed | 634, 127 |
| Lazy quiet generation, staged hash move, deferred quiets, capture-only pickers | +0.06%; none; −1.5%; −0.8 to −2.9% | 14-21 Dec | closed; `search-defer-quiets` parked until the extra pass goes | 1049, 1051, 1184, 1190, 814 |
| AVX2 move writer, 256-bit compress, `speed-zlut16`, `speed-nnz16`, pairing first-layer chunks | nothing measurable; slower; 0; −0.2%; not exact | 14-19 Dec | closed | 1004, 1053, 1191, 1281 |
| `speed-refresh-prefetch`, `perf-band-prefetch`, `ideas-bandref-blind-prefetch` | none; dropped; at most 1% | 18-21 Dec | closed | 1280, 1223, 734 |
| Smaller net rows (8 king blocks) for speed | −1.2% | 19 Dec | closed as a speed idea | 1045 |
| 14 Dec triage: handoff, exchange cutoffs, losing captures, castling, leaper, slider guard, skipped history reads | all under 2% | 14-15 Dec | off the queue | 1182-1185 |
| Short searches slower than they should be | not real | 23 Dec | closed | 154 |
| A separate AVX-512 (v4) download | +0.5 to +2.5% | 12 Dec | no | 1216 |

## Nets, data and labels

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Five data mixes at 1/10 scale (100k): 2023 Lc0 for half of 2024; 25% own; 60% own; oldest pool out; newer own data for the oldest pool | −1.7 and −1.3; −4.3; −0.8; +3.3 (November pair −3.2); −3.5; all ±6 | 26-27 Dec | closed, mix stays | 88, 171 |
| More positions with 30-53 material (`nnue-kb64a-mix`) | +4.4 [+0.1, +8.7] at 1/10, −0.6 [−4.5, +3.4] at full size (OB 166) | 26 Dec | closed; tested in the second half of training only | 123 |
| Labels from later positions (`td-labels-1226`) | 7.5% closer on own data, no better on Lc0 data | 26 Dec | closed; an argument for deeper searches in new self-play | 89 |
| Last layer tuned on game results (`net-tune-1226`) | +0.8 [−1.2, +2.8]; +1.29 [−0.22, +2.79], 70,000 games | 27 Dec | closed for this net; after the next big net (the layer before the last is not worth playing) | 105 |
| Refit of the last layer on training data (`net-refit-1223`) | about +0.1 Elo | 23 Dec | closed | 158 |
| Training on positions the search evaluates (`pos-pilot-1222`) | val-g19 +3.5% worse, limit +0.5% | 22 Dec | failed; lower shares, full-size net and result targets untested | 678 |
| Earlier threat inputs, "under attack" flags (`threat-net-ci`) | +7.3 ±3.7 at 200k, −0.4 [−4.2, +3.3] STC | 21 Dec | closed; replaced by the relation inputs | 533, 610 |
| Pawn-structure inputs (`nets-pawn-inputs`) | loss gain 78% of threat rows from scratch, none on the shipped net; +2.7% / +1.5% cycles | 22 Dec | parked; a cheaper lookup or a cheap 1/10 run | 688 |
| Hidden task: predict pieces under attack (`nets-threat-target`), and first that, then evaluation | loss +0.00056; +0.00026 worse | 22 Dec | rejected; a way to add it without taking width | 364, 264 |
| Weights shared across king squares and bands (`nets-shared-experts`) | loss +0.000054 | 22 Dec | unresolved; one retry with matched update sizes | 380, 330 |
| Peak learning rate held (`hold-s1`) | missed its line (0.019375) | 22 Dec | rejected | 240, 271 |
| Averaging the weights of successive nets | at most 0.000015, less than the rounding costs | 22 Dec | rejected | 278 |
| Net narrowed for each search | 12.9% of width, 3.3 cp error | 22 Dec | rejected | 278 |
| Learned routing table; output heads by material on `s4` | +10 and −8; +16 ±106 and −34 ±93 (loss x1e-6) | 22 Dec | rejected | 333 |
| Five king-and-band layout alone (`kb64-l5`); queen routing alone (`kb16m-q4`) | −1.8 [−7.9, +4.2]; +6.1 [−0.1, +12.2] and +3.0 [−2.9, +8.8] | 22-23 Dec | superseded by `kb64-a`, which has both; fallback `nets-kbband-b4` never needed | 164, 165, 281 |
| Longer training of the December recipe (`control-net-ci`) | −4.0 [−10.2, +2.2] STC, after +12.1 the day before | 21 Dec | rejected; length question open | 738 |
| WDL-skip 6 instead of 4 | −0.6 [−4.4, +3.3], 10,026 games (OB 74; −0.1 at 9,580 in the old plan) | 26 Dec | stay with 4 | 96 |
| No WDL-skip; lambda 0.1 | −13.4 [−21.5, −5.2]; −26.6 at full scale | 12-21 Dec | closed | 736, 1239 |
| Pair terms on top of the net (`ideas-c2-continue-fm`, `ideas-pairs-blind-rel`) | no gain beyond seed noise, +3 to +10.6% cost | 21 Dec | closed; a joint-training argument | 734 |
| Freeze or delay the material band | evaluation moves 50-185 cp | 21 Dec | closed; nets trained with overlapping bands | 734, 1280 |
| Fresh VPS data against old at equal size; fewer draws; more passes | +0.7 ±9.3; −10.4 ±9.5; −4.2 ±8.1 | 19-20 Dec | new data counts by volume only | 1223, 880 |
| 609M more of our own positions | −4.5 ±8.3 (2.8% of the samples) | 19 Dec | open question: the test could not see it | 1296 |
| Data test with the fleet's 252M positions | dropped at sizing | 21 Dec | about 1B fresh positions | 736 |
| Labels from 20,000-node searches | hardly better loss than 5,000 | 27 Nov, 22 Dec | parked; 100,000-node labels never tried | 34, 697 |
| Castling and en passant as inputs | dead on diagnostics | 22 Dec | closed | 697 |
| Choosing data by loss | 1% worse on validation | 12 Dec | games deferred | 1262, 1400 |
| Plain 8-bit feature weights by clipping | loss +0.00013 | 18 Dec | closed; 4-step grid is used | 1282 |
| 512-wide student net; g17 and g21 nets; g18 on the 4-step grid | no faster; +0.5; +2.6; −6.4 | 11-12 Dec | closed | 1259, 1260 |
| Faster CUDA kernels, same output (`cuda-adam-fused`) | all slower; at most 9.5% in theory | 21 Dec | closed | 614 |
| Another trainer (bullet) | loss 0.0269 against our 0.0266; ours 1.6-1.9 times faster on the 1080 Ti | 13 Dec | no switch; a claim needs a modern GPU, matched settings, two seeds | 1244, 1246 |
| Small CPU-trained nets as a second lane | 5 to 7 times faster trainer (`cpu-head-gemm`), no nets | 13 Dec | parked; GPU becomes the bottleneck | 1341 |
| Not tried on purpose (16 Dec): nets of 5-20 GB, best-first or proof-number search as the main search, learned gates beyond material bands, retrieval, comparator nets, SAT or plan search, table-lookup nets, bandit at the root | – | 16 Dec | reasons in `research-2026-12-16-cpu-options.md` | 994 |

## GPU and MCTS

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Quick games on the GPU beside the CPU search (`gpu-playouts`) | best weight −0.004 ±0.017 | 26 Dec | closed | 76 |
| GTX 1080 Ti helping one CPU game (`gpu-help`) | 1.00x at 1 s, 1.09x [0.97, 1.25] at 10 s, needed 1.15x | 26 Dec | closed; a card many times faster, or a much larger net made for it | 87 |
| Many GPU threads on one game; step split into small kernels | 1.9 to 5 times slower; nothing | 24 Dec | closed | 136 |
| GPU net matches to choose data or search rules | 1 of 8 recipes right at 1,000 nodes | 24 Dec | not for that use; 25,000 nodes is better (6 of 8) | 140, 79 |
| GPU engine for training data | a Ryzen 9600X alone made more on 24 Dec (50M against 32M positions an hour) | 24 Dec | whether nets learn from our own games comes first; the program is faster since | 139, 77 |
| Small hash tables on the GPU | −10 at 5,000 nodes to about −72 at 100,000 (OB 143-148) | 24 Dec | fine for short searches with the later 444 KB layout | 139, 112 |
| MCTS with Rustduck choosing or checking the move | 0-21-11 against plain Rustduck | 22 Dec | closed by the owner | 199-215 |
| MCTS on the GTX 1080 Ti | slower than one CPU thread | 23 Dec | paused; batching at 128 closed if it costs over 40 Elo | 133 |
| MCTS value net from our own search trees; larger value net | −37 [−48, −25]; not the limit | 23 Dec | closed | 168 |
| MCTS: untried moves by node mean; earlier stopping; more weight for net B; repetition and clock switches | −31 [−42, −19]; −25 [−34, −16]; −22 and −74; 0 | 23 Dec | dropped or off | 169 |

## Methods for testing

| Idea | Result | Date | Status; reopen when | A |
|---|---|---|---|---|
| Several switches in one match (`combo-factorial-1222`) | signs right, sizes 12-24 Elo off | 22 Dec | calibration failed, closed; stacks played as one change instead | 670, 1306 |
| Covariates, filtered books, shared control arms | save nothing | 21 Dec | closed | 616, 1315 |
| Cheap signals for a patch's result (`proxy-signals-1223`) | errors of 23-50 Elo a patch | 23 Dec | closed; `scripts/diag/proxy/power.py` checks a new one | 156 |
| Best-move agreement with Stockfish, 3,935 positions | does not see −16 Elo | 19 Dec | closed | 1292 |
| Drift-position suite | does not predict | 12 Dec | diagnostic only | 1260 |
| 1/100-scale nets; 1/30 for recipes | wrong on lambda | 13 Dec | 1/10 for recipes, 1/30 for shapes only | 1239 |
| Error on searched positions as a net screen | ranked two layouts the wrong way round | 22 Dec | closed | 680 |
| Hash 16 against 256 as the reason for lost gains | did not restore them | 21 Dec | closed; everything runs at 256 | 531 |
| Balanced-book short-clock test | no decision depends on it | 20 Dec | only if attribution would change priorities | 867, 1385 |
