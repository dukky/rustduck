# Our search against the Chess Programming Wiki, 22 December 2026

What does each search technique do according to the [Chess Programming Wiki](https://www.chessprogramming.org), and what does our code do?
Our side was read from the code (main at `35b8b312`), not from names or comments. Line numbers are in `src/search.rs` unless another file is named.
No games, timings or node counts were run for this comparison. Elo and pass chances in the ranking are guesses for a [0, 5] SPRT.

**Sources.** The wiki was read through a tool asked for descriptions in words only, and no engine code or link to an engine was opened. The tool's
summaries can be wrong or miss things, so "the wiki does not say" means "the summary did not say". A few numerical details came through by accident;
where they matter they are not repeated here. Margins and sizes for anything built from this list must come from our own measurements.

**Verdicts:** same, partly, absent. "Tested" lists games on our engine, 95% intervals; most November tests are on a much older engine and net.

## Main findings

1. **Three gaps are proposed for building first:** what a failed null move reveals, the previous move's history in reverse futility, and fail-high reductions.
2. **The strongest untested gap after those is correction history keyed on threatened pieces.** It waits for `idea-corr-pair-1222`, which edits the same lines.
3. **Most other differences were tested and did not pay.** Using an unfinished iteration is the clearest case: a real gap, correctly tested, no gain.
4. **Two gaps are smaller than they look.** Relative history's purpose is partly covered by our bounded updates and maluses. Null-move conditions differ, but every version tried was level.

## Reductions

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Late move reductions | Reduce by depth and move number, adjusted by context: less for checks, killers, PV nodes, improving; more at expected cut nodes, for poor history, when the table move is a capture | Same scheme for quiets out of check (2470-2541), plus less when the child's eval is near alpha (2531) and when the position was on the PV (2521) | partly | No term for a capturing table move: `ttcapture-lmr` +3.3 [-0.5, 7.1], retest -3.9 [-9.7, 2.0]. In check nothing is reduced (`idea-evasion-lmr-1222` is playing) |
| LMR exemptions: passed pawn moves, saving a threatened piece | Some programs do not reduce these | Neither. Escapes only get an ordering bonus (540-556) | absent | `h1-adv-pawn-push` (pushes to the sixth rank or beyond) was built on 20 Nov; no game result found. Saving a threatened piece is part of proposal 1 |
| LMR for captures | Captures are usually exempt | Built, switched off (2542-2560) | same | Four variants pooled -3.6 [-6.2, -0.9]: closed |
| Re-search depth after a reduced fail high | Full depth; some adjust it by the reduced result | Always full depth (2582) | partly | `feat-lmr-deeper` -7.6, `feat-lmr-deeper-only` +0.5, `research-steer-deeper-50` -3.5, `research-steer-shallower-10` -2.2 (LTC): tested on recent code, closed |
| Internal iterative reductions | Reduce when there is no table move, mostly at PV and expected cut nodes; some reduce further when an earlier deep search left no move | One ply at every node type from depth 4 (2006) | partly | Fail-low nodes store no move (2710), so repeat all-nodes are reduced every time; the table probe allows for it (1920-1922). `iir-cutnode` (an extra ply at cut nodes) +0.1 [-7.5, 7.6] on an old base. Leaving all-nodes out was not found in games; November's offline screen of IIR variants was noise |
| Fail-high reductions | At expected cut nodes, reduce when the static eval less a static threat estimate still reaches beta | Nothing | absent | Proposal 3. Relatives: `nmp-gap-200` +1.1 [-1.4, 3.5], `hindsight-150` -2.3 [-7.9, 3.2] |
| Null move reductions | A null-move fail high reduces the node instead of ending it; safer in zugzwang | A fail high always ends the node (2060) | absent | Verification, the usual safeguard, overturned 0.2-0.3% of cutoffs from depth 10 (`revisit-nmp-verify`): little to win |
| RankCut | Reduce late moves by the measured chance that a better move is still to come | Fixed move-count and history rules | partly | In plan.md as an idea; `lmp-deeper` was its first step: +1.8 [0.3, 3.4], then -0.9 [-4.9, 3.0] at LTC |

## Pruning

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Null move pruning | Not in check, not with pawns only, not twice in a row; reduction grows with depth and often with the eval's lead over beta | Those conditions (2010-2015); reduction from depth only (2033) | partly | Eval-scaled reduction: `nmp-tune` +0.8 [-3.8, 5.4] (three changes at once), `nmp-gap-200` +1.1 [-1.4, 3.5]; now in `stack-1222` |
| Null move verification | Confirm a fail high without the null move | None | absent | First version was wrong; the correct one was closed without games on 22 Dec, too few cutoffs overturned |
| Threat move from a failed null move | The reply that refutes the pass shows the threat; use it for ordering and extensions | The failed score and the reply are dropped (2057-2066) | absent | Proposal 1. `search-null-refuted-lmr` used the score only; no game result found. November's offline screen of null-move threat variants was noise |
| Reverse futility pruning | Margin by depth, smaller when improving, adjusted by the previous move's history; often skipped at nodes once on the PV or when the table move is missing or a capture; some return a value between eval and beta | Margin by depth and improving (1987-1994); returns the eval (1996) | partly | Previous move's history: proposal 2, not found in the test log. Skip conditions: not found. Return value: `rfp-blend` -1.5 [-7.5, 4.5] |
| Futility pruning | Skip quiets that cannot reach alpha; not in check, not for checks, not near mate | Same, to depth 8 (2364-2401) | same | History term exists, off (`futility_hist_mul` 0) |
| Move-count pruning | Stop trying quiets after enough moves | Depth 1-3 only (2332-2357) | same | Deeper: see RankCut. Improving term: `lmp-improving` +2.0 [-2.6, 6.7] |
| History leaf pruning | Skip late moves with poor history near the leaves | None; quiet pruning ignores history | absent | `history-pruning` +0.4, `feat-history-prune` -1.3, `search-depth-histprune` +2.0 [-0.6, 4.5] then +0.3 [-1.9, 2.4]: enough games, closed alone |
| Razoring | Drop to quiescence when far below alpha at low depth; modern forms confirm with quiescence | Depth 1-2; returns the quiescence score (1970-1980) | same | Deeper: `razoring` +3.0 [-0.8, 6.9], `retest-razoring` -5.8 [-11.6, 0.1] |
| ProbCut | A shallow search far beyond the window predicts the deep one | Captures only, quiescence then a reduced search (2074-2155) | same | Table-capture shortcut -2.1 [-6.5, 2.3]; multi-ProbCut closed at fixed nodes |
| Multi-cut | Several moves failing high in reduced searches end the node; modern form comes from the singular search | Modern form (2280-2284) | same | |
| Exchange pruning of quiets and captures | Skip moves that lose too much material | Both, by depth, captures also by history (2405-2445) | same | |
| Mate distance pruning | Tighten the window by the shortest possible mate | Yes (1888-1899) | same | |
| Uncertainty cut-offs | Below a PV node, give up on a failing cut node early and flag it for re-search | None | absent | The wiki reports small savings, useful mainly with poor ordering; ours is good at cut nodes |

## Extensions

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Check extension | One ply; some leave out checks that lose material | Every node in check (1883-1886) | partly | Losing checks: `idea-safe-check-ext-1222` is playing |
| Singular extension | Extend the table move when all others fail a lowered window | Yes, with a limit per path (2235-2291) | same | Double extension: -2.6 [-8.2, 2.9] and -3.6 [-9.5, 2.2] |
| Passed pawn extension | Extend pushes to the last ranks | None | absent | See LMR exemptions |
| Recapture extension | Extend forced recaptures, sometimes at PV nodes only | None | absent | `feat-recapture-ext` -0.5 [-4.5, 3.5] |
| One-reply extension | Extend when only one move is legal; needs a limit | Only the check extension | absent | Not found in the test log. Would add to a tree that already grows too fast |
| Mate threat and Botvinnik-Markoff extensions | Extend when the null move reveals a mate, or the same threat two plies apart | None | absent | Not found in the test log. Both need proposal 1's threat move first. The wiki warns the tree can explode |

## Move ordering and history

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Stage order | Table move, winning captures, killers, quiets by history, losing captures | Same (952-974) | same | |
| History | Side, from, to; bonus for the cutting quiet, malus for quiets tried before it; bounded updates | Same, also split by whether the squares are attacked (498-505, 2658-2665) | same | More than the wiki describes. Quiets tried before a cutting capture get no malus (2648) |
| Relative history | Divide by how often a move was tried, so rare good moves are not buried | Maluses and bounded updates (605-612) | partly | Same aim by another route; no count of tries is kept |
| Continuation history | Previous move, own move before that, and further back | Previous move only (570-580) | partly | Two plies: +1.2 [-2.8, 5.1] on 8,004 games; now in `stack-1222`. Further back: no test on today's scale |
| Capture history | Piece, square, victim; bonus and malus | Same (662-684), for ordering and exchange pruning | same | Ordering in quiescence and ProbCut: -3.7 [-11.1, 3.8], closed |
| Killer moves | Two or three per ply; some also try those from two plies earlier | Two per ply (2654-2657) | partly | Two plies earlier: not found in the test log. Reset per parent: -0.4 [-3.2, 2.4] |
| Countermove | The reply that refuted the previous move | Same (693-695, 2650) | same | |
| Root ordering | By subtree size of the last iteration | Best move first, then the ordinary scores (1604-1615) | partly | `root-order-nodes` +0.6 [-2.8, 4.0] on 10,944 games: closed |

## Correction history

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Pawn, non-pawn, minor piece keys | One table each | All three (98-132) | same | |
| Last move | The previous move | Our "continuation" table (148-151) | same | The name hid the next row |
| Continuation | The last two moves together | None | absent | `idea-corr-pair-1222` is playing |
| Threats | The set of pieces that can be captured | None | absent | Not found in the test log. First in the bank |
| Material, major piece keys | Overall material; kings, rooks and queens | Neither | absent | Material keys were planned in December, never tested. The net picks an expert by material, so less may be left to correct |
| Correction size as a measure of complexity | Adjusts LMR and reverse futility | Not used | absent | LMR: `feat-corr-lmr` 0.0 [-3.5, 3.5] |
| When to update | Not in check, best move quiet or none, bound agrees with the error | Same (237-263) | same | |

## Table, quiescence, windows

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Table cutoffs and replacement | No cutoffs at PV nodes; buckets with depth and age | Same (1922; `src/tt.rs` 243-310) | same | |
| Enhanced transposition cutoff | Look for a cutoff in the children's entries, away from the leaves | None | absent | `search-child-tt-cut-r1` -0.9 [-8.6, 6.8] at fixed nodes: closed by its rule |
| Quiescence: stand pat, exchange pruning, evasions | Stand pat unless in check, skip losing captures, all evasions | Same (2734-2895) | same | |
| Delta pruning | Skip captures that cannot reach alpha; off in late endgames | None | absent | Removing it gained +9.8 [2.3, 17.3]; `qs-delta-eval` -2.6 [-6.0, 0.7]: closed |
| Checks in quiescence | Some try checks after the captures, first plies only | None | absent | `qs-quiet-checks` (21 Nov) found blunders earlier; no game result found. A wider form with losing contact checks grew the tree 19-21% |
| Aspiration windows | Start narrow, widen only the failing side by growing steps | Only the failing side, constant steps (1427-1468) | partly | `aspiration-widen-r2` -1.8 [-9.3, 5.7] on an old base. A growth setting exists, off |
| Internal iterative deepening | A shallow search to find a first move | Replaced by the reduction | same | |
| Principal variation search | Null window after the first move, re-search inside the window | Same (2562-2618) | same | |

## Time and threads

| Technique | The wiki | Ours | Verdict | What differs, and tests |
|---|---|---|---|---|
| Soft and hard limits | One checked between iterations, one during the search | Same (1548-1576, 1359-1378) | same | |
| When to extend or stop | Best-move changes, score trend, share of nodes, one legal move, an obvious recapture | Stability, score drop, node share (1360-1373), one legal move (1268) | partly | No recapture rule and no score trend beyond one drop. Both would overlap with the running time tune (OpenBench 26) |
| Using an unfinished iteration | Its result can be used; take more time after a sharp drop | Thrown away (1327-1329) | absent | `search-behind-partial-r`: +12.9 ±7.0 at 50k fixed nodes, **-3.3 [-9.3, 2.7] at LTC**. Closed. The 17 Dec search audit wrongly calls it a reduction |
| Pondering | Think on the opponent's time | None | absent | CCRL tests with it off |
| Lazy SMP | Shared table, helpers at different depths, final move by a vote of the threads | Shared table, depths spread by one (1496-1533); the main thread alone picks the move | partly | Voting: not found in the test log. No effect with one thread |

## Ranked gaps

**Proposed for building first**

| # | Gap | Elo | Pass | Why, and the case against |
|---|---|---|---|---|
| 1 | Threat move from a failed null move: order and reduce less the quiets that save the piece | +2 | 15% | New information without extra search. Against: the offline screen of threat variants was noise, "defensive exemptions" gained nothing at 50k nodes in December, and ordering has a low ceiling (2-7 Elo) |
| 2 | Previous move's history in the reverse futility margin | +1.5 | 12% | Almost free. Against: three margins scaled by eval uncertainty gained nothing at fixed nodes |
| 3 | Fail-high reduction at deep expected cut nodes | +1 | 8% | Aims at growth with depth. Against: overlaps with the margin-scaled null move in `stack-1222`; smaller trees have often lost Elo |

**Bank, in order**

| # | Gap | Elo | Pass | Waits for or notes |
|---|---|---|---|---|
| 4 | Correction history keyed on threatened pieces | +2 | 12% | `idea-corr-pair-1222`. Needs a threat map at every evaluated node, so time it first |
| 5 | Advanced passed pawn moves kept from pruning and reduced less | +1 | 9% | Rebuild `h1-adv-pawn-push`, limited to passed pawns |
| 6 | Reverse futility skipped at nodes once on the PV | +1 | 8% | After proposal 2 (same lines). The PV flag already paid in LMR (+3.0 [0.5, 5.5]). **Closed 23 Dec:** a deeper search overturns 7.2% of these prunes, three times the usual rate, but they are only 0.04% of all prunes. No games |
| 7 | IIR not applied at expected all-nodes | +0.5 | 7% | More nodes; the offline screen was noise. **Closed 23 Dec:** fewer wrong verdicts (4.7% to 3.4%) but 67% more nodes there, no better value than at cut nodes. No games |
| 8 | Killers from two plies earlier | +0.5 | 6% | Another form of information we have. **Closed 23 Dec:** brings the cutoff forward in 0.9% of cases and delays another in 3.3%. No games |
| 9 | Safe quiet checks at the first quiescence ply | 0 | 6% | Rebase `qs-quiet-checks`; measure the node cost first |
| 10 | Continuation history further back | +0.5 | 6% | Only if `stack-1222` passes |
| 11 | Growing aspiration steps | +0.3 | 4% | Setting exists; for a parameter tune, not a test of its own |
| 12 | Material or major-piece correction keys | +0.5 | 5% | After 4 |
| 13 | Recapture rule and score trend in time management | +0.5 | 5% | After the time tune |
| 14 | One-reply, mate threat and Botvinnik-Markoff extensions | 0 | 4% | Only if proposal 1 shows the threat signal is real |
| – | Thread voting | – | – | Worth a test when multi-thread strength matters |

**Not worth reopening without a new reason:** delta pruning, history pruning alone, adjusted re-search depth, capture LMR, root ordering by nodes, the
unfinished iteration, null-move verification, enhanced transposition cutoffs, double extensions, recapture extensions.

## Not checked

Parallel search beyond Lazy SMP, and wiki pages on evaluation and endgame tables. "Not found in the test log" means that `scripts/tried.py` and a search of
the branch names showed no game result; private notes may hold more.
