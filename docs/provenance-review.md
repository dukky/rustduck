# Provenance review

This is the public record of where Rustduck's (formerly rustfish's) search code and constants come from: what was checked,
what was found, what changed and what is still open. It summarises the internal review of 4 Dec 2026
(kept in full on branch `provenance-review`) and is updated as items close. Last update: 26 Dec 2026
(everything up to `ddd1b1a1`, the engine of 1.1; see "Changes after 1.0" below and "Open items" at the end).

## What was checked and how

All engine code was written for this project. As far as our reviews have found, no released version contains code
copied from another engine. Because most of it was written by AI coding agents (see the README's AI disclosure), we
also checked the *values* in the code: an agent can reproduce a well-known engine's constants from memory without copying a line.
The review went through the search's distinctive formulas and numbers, compared them with published
descriptions (Chess Programming Wiki, papers) and with well-known public engines, and sorted each into:

- **Keep**: a published, generic technique in our own expression, or values we measured ourselves.
- **Retune**: the technique is generic, but a specific value or combination of values matches a public
  engine and was not derived here. These are replaced by values we measure ourselves.
- **Rewrite**: a distinctive structure or text taken from elsewhere. None was found in code; one comment
  named another engine (item 2c).

## Items

| # | Item | Finding | Status |
|---|---|---|---|
| 2a | TT victim choice (depth minus a per-search age penalty) | Textbook structure (Chess Programming Wiki, "Replacement Strategies"). The age weight of 8 plies per search matched Stockfish's value and was not derived here. | **Replaced by our own value: 10.** A node-count grid's pair (age 4, slack 8) lost a non-regression test (-3.8 Elo [-6.7, -1.0], 15,552 games). An Elo grid followed (200k nodes, 2 MB hash, 1,200 games per value, one value changed): age 6 -4.3 +/- 10.5, age 10 +9.0 +/- 9.9 against 8. Age 10 passed a non-regression test (+1.7 [-3.5, +6.9], 4,032 games) and is on main since 7 Dec 2026. |
| 2b | TT same-key overwrite slack | Textbook rule ("keep a clearly deeper entry from this search"); the slack of 4 plies matched Stockfish's value. | **Kept after our own measurement.** In the same Elo grid, slacks of 2 and 6 measured -0.9 +/- 10.6 and +2.3 +/- 10.6 against 4: no better, so 4 stays. |
| 2c | A comment in `src/tt.rs` described the slack as "Stockfish-style" | The comment was accurate about where the value came from. | Rewritten to state the history: the slack matches Stockfish's value and was kept after our own grid; the age weight comes from our grid. |
| 3a | Quiet history indexed by whether the from- and to-squares are attacked | A published idea used by several open-source engines; we have not established who first published it. Our table layout, encoding and update are our own. | **Keep.** Credited in `CREDITS.md`. |
| 3b | History "gravity" update (bounded, self-correcting increments) | Published idea, standard form. | **Keep.** Credited. Moving the bound (15000 vs 16384) measured the same. |
| 3c | History bonus, malus, decay, and how search reads history | Our own design and values (SPSA-tuned). | **Keep.** |
| 3d | Singular extension: margin, minimum depth, TT-depth requirement, verification depth, multi-cut, negative extension | Textbook technique (Anantharaman, Campbell and Hsu; multi-cut by Björnsson and Marsland). The full set of values matched one public engine's block of about 2020; each value alone is a natural choice. | **Closed: every value now comes from our own SPSA or measurement.** The margin and minimum depth are tuned by our own SPSA (480 iterations at 50k nodes: minimum depth moved from 8 to 7; the margin stayed at 2 cp per ply; a later SPSA of ours, tuned stack 3a on 12 Dec, moved it to 2.5 cp per ply, item 4l; that was undone, and the joint tunes of 24 and 26 Dec set 1.75 and 1.81, items 5a and 5h). The other four were made tunables (`SeTtDepthSlack`, `SeVerifyDepthOffset`, `SeMultiCutBlend16`; 6 Dec) and measured one at a time in our own grid (50k nodes, 1,200 games per value, one value changed): TT-depth slack 2/4 vs 3: -2.0/+1.2 (flat, 3 kept; tuned stack 3a's SPSA later set it to 2, item 4l; undone, item 5a); verification offset 0/2 vs 1: -13.6/+5.8, so the verification search is now one ply shallower, `(depth-2)/2` (undone on 23 Dec, item 5g; STC +5.55 [+1.76, +9.34], 8,640 games, 7 Dec); multi-cut blend 8/16 vs 0: +0.9/+0.6 (flat, 0 kept); negative extension 0/2 vs 1 ply: -12.2/+2.9 (1 kept; 2 is within noise). |
| B3 | Quiet/capture SEE pruning margins | Standard form; values are tunables. | **Keep.** SPSA-tuned (now 11 and 98, item 4q). |

## Changes merged since 6 Dec 2026

Each engine change below passed the merge queue (`docs/development.md`); results are from
`log.jsonl` on the `queue-state` branch. STC and non-regression tests are 10+0.1, LTC 60+0.6, net gates
5+0.05; Elo with 95% intervals.
"Speedup" means bench- and eval-identical, accepted without games.

| # | Item (commits) | What it is | How the values were reached | Status |
|---|---|---|---|---|
| 4a | SPSA stages 2a, 2b and 3 (`e5e2dd3`, `ca8f550`, `067f815`, `56e7ca8`; 6 Dec) | New tunables for parts our per-node diagnosis found weak: razoring margins split from move futility, an eval margin for null-move pruning, a fractional "not improving" LMR term. New values for the LMR table and adjustments, move futility, razoring and NMP. | Our own SPSA runs at fixed nodes (long runs). The new tunables started at bench-identical defaults (razor 114/220, NMP margin 0); SPSA moved them (razor 117/226, NMP 7, move futility 78). Merged on LTC: +4.43 [+0.94, +7.91], 9,576 games. | **Keep** (our tuning). |
| 4b | Singular extension values (`d857cef`, `81d45b8`; 6-7 Dec) | See item 3d. | Our own grid, one value at a time. | **Closed** (3d). |
| 4c | TT age weight 10 (`fec8a61`; 7 Dec) | See item 2a. | Our own Elo grid. | **Closed** (2a). |
| 4d | Fixes: GUI-sent `movestogo` honoured, capped at 80 (`fa17b5f`); no aspiration window before a Lazy SMP helper has a score (`bfbe9fd`); quiescence TT cutoffs respect the upcoming-repetition draw floor (`40dc25a`); all 6 Dec | Bug fixes found by our own audit and tests; each has a regression test. | The movestogo cap of 80 is a sanity bound we chose; no other constants. | **Keep.** |
| 4e | Search coupling step 1 (`c34be71`; 10 Dec) | The remaining hard-coded search numbers became tunables so SPSA can reach them: futility/SEE/ProbCut/IIR depth limits, aspiration widening, the time-management score-drop margin, correction-history weights and limits, capture-history divisors, history update percentages. | Defaults are the code's earlier values (bench-identical). Several have since been moved by our SPSA (4g, and the margins/history groups to follow). The rest still have their original values, which were set when each feature was written here; they were not measured one by one: `FutilityMaxDepth` 8, `SeeQuietMaxDepth` 8, `SeeCaptureMaxDepth` 6, `ProbcutMinDepth` 5, `IirMinDepth` 4, `AspirationWidenMul` 2, `ScoreDropMargin` 40, `ScoreDropExtendPct` 125, `CaptureHistoryDiv` 8, `CaptureHistorySeeDiv` 64. These are small depth limits and divisors; the 4 Dec review did not list them one by one. | **Keep**; open to SPSA (queued groups). |
| 4f | Search coupling step 1b (`c5c0a69`; 11 Dec) | One quiet-history signal (main + continuation history) now feeds late-move pruning, move futility and the quiet SEE prune, and makes the LMR history adjustment continuous instead of a yes/no step. | Our own design. The LMR offset and slope (288 and 1024 per 16384) come from our own least-squares fit of the old step on the history value over 935k reduced quiet moves at bench depth 15; the three pruning multipliers start at 0 (off) and are set by our SPSA. Merged on STC +2.64 [+0.64, +4.65], 31,680 games; the LTC check ended without a decision (+1.2 [-2.25, +4.65], 9,576 games), so the merge stands. | **Keep** (our design and fit). |
| 4g | Tuned stack 1 (`f5e7385`; 11 Dec) | New defaults for the LMR group and the correction-history group. | Two local SPSA runs of ours at 50k nodes (LMR: 45 rounds x 4 shards x 40 iterations; correction history: 50 rounds). Largest moves: `LmrNotImproving1024` 295 -> 192, `LmrTableBase` 500 -> 448, `CorrBonusDepthDiv` 8 -> 6, `CorrWeightPawn` 64 -> 57, `CorrWeightMinor` 40 -> 47. STC +5.15 [+1.38, +8.91], 8,640 games. | **Keep** (our tuning). |
| 4h | Correction history (`3ca098d`, 13 Nov; weights tuned in 4g) | Tables that learn how far the static eval misses the search result for a pawn structure, the non-pawn pieces of each side, minor pieces and the previous move, and correct the eval by a weighted sum. A publicly described technique used by several open-source engines (we have not established who first published it). | Our structure (which slices, gravity-bounded entries, when to update). The first weights (64/56/56/40 + 40 per 1024) and the depth/8 bonus were set when it was written, not measured; our SPSA has since moved them to 57/48/48/47 + 39, limit 1029, depth/6. Whether the first values matched another engine was not checked; the current ones come from our tuning. Merged 13 Nov at +12.8 [+6.9, +18.6]. | **Keep.** Credited in `CREDITS.md`. |
| 4i | Feature-transformer storage `FtStore` (`32170b1` ... `943bef0`; 10-11 Dec) | NNUE inference: nets whose first-layer weights fit in 8 bits (or are multiples of 4 that fit after dividing) are stored and summed in 8 bits, which halves the memory the hot loop reads. Exact: such a net evaluates bit-identically to its 16-bit load. | Our own code and kernels; no tuned constants. The current net (4m) does not fit i8 or i8x4; see 4n for its 10-bit rows. Merged as non-regression (-1.27 [-3.86, +1.31], 15,552 games) and as a speedup. | **Keep.** |
| 4j | Nets gen 15 (`18c3fc5`, 6 Dec) and gen 18 (`53adb5b`, 10 Dec; replaced by 4m) | Networks trained by our trainers on our own self-play plus Lc0 test80 data (see 4k). | Our training recipe: gen 15 = gen 14c's recipe for 8 epochs on 3x the T80 positions (net gate +12.93 [+4.77, +21.11], 2,016 games); gen 18 = gen 15's recipe with our trainer's WDL-skip 4 option (STC +6.03 [+1.48, +10.59], 6,336 games). Gens 16, 17 and 21 and an 8-bit-storage variant of gen 18 failed their gates and were not merged. | **Keep.** |
| 4k | Lc0 test80 training data (from gen 14, 5 Dec) | Positions from the Leela Chess Zero test80 run (2024), via public binpacks, mixed with our own self-play. | The data is used as published. It is under the Open Database License 1.0 (contents under the Database Contents License 1.0); the embedded net is a Produced Work, with the required notice in `CREDITS.md` and the README. The March 2024 month is held out for validation and never trained on. | **Keep**; notice in place. |
| 4l | Tuned stack 3a (`0f3d6cd`; merged 12 Dec) | New defaults for the singular-extension group and the classic pruning group. | Two SPSA runs of ours: singular group on the desktop (1,120 iterations at 50k nodes): `SeMarginPerDepth16` 32 -> 40, `SeTtDepthSlack` 3 -> 2; classic group on the laptop (1,800 iterations): reverse-futility margins 43/82/257 -> 42/87/244, `FutilityMarginD2` 220 -> 217, `LmpLimitD2` 9 -> 10, `LmpLimitD3` 13 -> 14. STC +4.83 [+1.42, +8.23], 10,944 games. Its LTC check was still queued on 12 Dec. | **Keep** (our tuning). |
| 4m | H1536 net (`ecd68ce`; merged 12 Dec, on main) | The gen 18 recipe (4j) with a 1536-wide first layer instead of 1024; same data (our self-play plus T80, March 2024 held out, see 4k), same trainer options. | Our trainer and recipe; the width is our choice. It scored 1.77% lower validation loss than gen 18 on our own held-out set and passed STC +11.90 [+6.07, +17.73], 4,032 games. The five-merge LTC check against `81d45b8` scored +33.3 [+19.6, +47.2] over 648 games, including other net and search changes. Rounding a finished net to the 8-bit grid after training cost -6.4 Elo on gen 18; the merged successor (4r) is trained onto the grid instead. | **Replaced by 4r.** |
| 4n | `FtStore` i10 (`c9945de`; 12 Dec) | A 10-bit storage kind for the H1536 net's first-layer rows (all its weights lie in [-512, 511]): 1.25 bytes per weight, decoded to exactly the 16-bit values, so evaluation is bit-identical. `auto` picks it only where the 512-bit fused update runs (AMD Zen 5 by default). | Our own code; no tuned constants. The `auto` rule comes from our own interleaved speed measurements on CI runners: +1.6 to +2.6% on Zen 5, -8 to -14% on other x86 CPUs and Apple M3, which therefore keep 16-bit rows. Accepted as a bench-identical speedup. | **Keep.** |
| 4o | 512-bit VNNI head first layer (`90e9a80`; 12 Dec) | The sparse first head layer computed with 512-bit `vpdpbusd`, selected only where the 512-bit update is (Zen 5). Exact: identical sums. | Our own kernel; no tuned constants. Measured on our desktop (Ryzen 9600X, interleaved): +1.6 to +2.9% with the H1536 net. Accepted as a bench-identical speedup. | **Keep.** |
| 4p | Eval cache 8 MB -> 32 MB (`f98cbdd`; 12 Dec) | The per-thread memo of NNUE evaluations (full-key, so exact) grows to 4M entries. | Size chosen from our own measurements: NNUE evaluations -4.8% in long searches (repeat evaluations 2.05M -> 0.88M); interleaved timings of 21, 22 and 23 bits on the laptop picked 22 bits (32 MB). Costs 24 MB more memory per search thread. Accepted as a bench-identical speedup. | **Keep.** |
| 4q | Tuned stack 3b (`ec16500`; merged 12 Dec) | New defaults for the second margins group. | Our own SPSA on the desktop (1,120 iterations at 50k nodes, run on the tuned-stack-2 build, which later failed its test): `SeeQuietMargin` 19 -> 11, `RazorMarginD1` 117 -> 129, `RazorMarginD2` 226 -> 287, `NmpEvalMargin` 7 -> 22, `LmrChildEvalMargin` 13 -> 10, `ProbcutMargin` 223 -> 228, `SeeCaptureMargin` 96 -> 98, `RfpDeepStep` 91 -> 92. STC +2.59 [+0.60, +4.57], 31,552 games. Its LTC check was still queued on 12 Dec. | **Keep** (our tuning). |
| 4r | H1536 i8x4 net (`c4d4828`; merged 12 Dec) | The H1536 net (4m) fine-tuned so that every first-layer weight is a multiple of 4 within [-508, 508], so `FtStore` loads it in 8 bits (i8x4, exact; 4i). | Our own trainer option (`--ft-step 4`: the first layer's forward pass uses weights rounded to the grid, and the export is on the grid), 0.75 epoch at learning rate 1e-5 -> 1e-6 on the same data as 4m. Validation loss on our held-out set +0.03% against 4m (rounding after training without fine-tuning: +0.23%). +9.6% NPS on Zen 5, +3.0% on Apple M3. STC +6.47 [+2.05, +10.89], 6,336 games. | **Keep.** |
| 4s | Time management: base allocation x1.07 (`edecf70`; merged 12 Dec) | The soft time target per move (clock / moves to go + increment) is scaled by `TmBasePct` before the existing caps; the hard limit follows the soft target as before. | Our own ladder analysis (1,760 games at 120+1): Rustduck used 3-5% less total thinking time than its opponents and finished long games with more clock left, with no time losses. 107 was our choice to close that gap. LTC gainer test +5.45 [+1.36, +9.54], 6,120 games. | **Keep** (our measurement). |
| 4t | `Hash` default 64 -> 256 MB (`7fffbf8`; 12 Dec) | Default size of the transposition table. | CCRL's submission guidance asks for 256 MB by default. Our own check: Hash 256 vs 64 at 30+0.3, -13 +/- 17 (320 games), no difference; allocation 14-80 ms. Bench sets its own size, so the node count is unchanged. | **Keep.** |

## Changes after 1.0 (13 to 26 Dec 2026)

This table was made from the merge log and the commit messages. Unlike the 4 Dec review, it did not compare each new
value with other engines. Commits are on `main`, except 5n and 5o. Test names and results are from `log.jsonl` on the `queue-state` branch unless noted.

| # | Item (commits) | Where the idea comes from | How the values were reached | Status |
|---|---|---|---|---|
| 5a | Tuned stacks 3a and 3b undone (`e8b21706`, 13 Dec) | – | Both were in 1.0. 3a lost its long test (-6.3 [-11.2, -1.4]); 3b was level. The earlier values are back, among them `SeTtDepthSlack` 3 (item 3d). | **Closes** the open item on 3a and 3b. |
| 5b | Singular extensions limited along one line (`fc47f501`, 17 Dec) | Our own diagnosis: these searches were about 40% of a deep tree. | One extension per two plies from the root, our choice; +3.9 [+0.4, +7.4] at long time control. | **Keep.** |
| 5c | Correction-history values (`3c5c6fa0`, 19 Dec) | Item 4h. | Our own SPSA; +3.3 [+0.8, +5.8]. | **Keep.** |
| 5d | "Was on the main line" flag in the hash table, reducing such moves less (`cb837c42`, `ac9f2e36`, 19 Dec) | A publicly described idea used by several engines; first publisher not established. Credited. | The term is our own; its size, one ply, is a round number, not tuned. +3.0 [+0.5, +5.5]. | **Keep.** |
| 5e | Networks with input weights chosen by faced material (`1b8af3de`, `cc39ca13`, 19-20 Dec), then by material and queen (`61222497`, `8447317b`, 24 Dec) | Public write-ups of Triumviratus 8.0, 8.1 and 9.0. Credited. | Boundaries other than the queen, king blocks, trainer and recipe are our own. Data: our self-play and Lc0 test80 of January, February, April, May and June 2024; March 2024 is held out (item 4k). +11.8, +12.1 and +7.9 in their gates. | **Keep**; the data notice is unchanged. |
| 5f | Opponent's clock in time management (`8d19b950`, 21 Dec) | Current Stockfish also uses the clock difference. Credited. | Our own formula and limits; 25% is our choice. +5.5 [+1.5, +9.5]. | **Keep.** |
| 5g | Three earlier merges undone (`e9f66702`, 23 Dec): verification depth of singular extensions (3d), continuous history term (4f), nine reduction values (4g) | – | They missed our keep rule at long time control; undoing them passed one test fixed beforehand (+3.9 over 5,020 games). `SeVerifyDepthOffset` is 1 again. | **Keep.** With 5a, `SeTtDepthSlack` 3, `SeVerifyDepthOffset` 1, `SeMultiCutBlend16` 0 and the negative extension of 1 ply are the original values of 3d; the margin and minimum depth are not (5h, 3d). |
| 5h | Reductions summed in 1/1024 ply (`2d90643b`, `2c655317`), the joint tune of 18 values (`49b0b98a`, 24 Dec) and the joint tune of 20 values (`4cb09edb`, merged 26 Dec) | Our own diagnosis. | Our own SPSA: 20,076 games (`tune/joint-1224.json`), then 24,002 games plus 24,000 on a graphics card (`tune/joint-1225.json`). Among them the singular margin `SeMarginPerDepth16`, 32 to 28 to 29 (2 to 1.81 cp per ply). First tune alone: +10.5 [+6.2, +14.9], 6,000 games at 60+0.6. Second: +2.9 [+0.5, +5.2], 19,656 games at 60+0.6, merged by the rule for a test that reaches its game limit. | **Keep** (our tuning). |
| 5k | Double singular extension (`ca0e1d1e`, 25 Dec) | A publicly described refinement used by several engines; first publisher not established. Credited. | Off the PV only; it draws on our own limit per line (5b). The margin 48 cp was the median gap in our own counts, then 44 by the second joint tune. +6.1 in 4,834 games at 60+0.6. | **Keep.** |
| 5l | Network of 24 Dec (`b8b47ba6`): first small layer 16 wide, one neuron straight to the output, no separate linear output | The direct neuron follows the split known from Stockfish's networks (`docs/nnue-deeper-head.md`). Credited. | Own trainer and code; same data, seeds and recipe as the network before it (5e). +11.9 [+7.8, +15.9], 8,002 games at 10+0.1. | **Keep**; the data notice is unchanged. |
| 5m | Pruning margins that depend on the material on the board (`9766b7af`, `MarginFullPct`) | Our own games: stronger opponents gain on us while the board is full. | -8% by the second joint tune (5h). Its size measured alone: -2.8 [-6.8, +1.3], 12,020 games at 10,000 nodes a move. | **Keep** as part of the tune. |
| 5n | Short thinking time once the tablebases have decided the root (`6bd92fd1`, 26 Dec) | Our own finding while testing 1.1. | Own rule: an eighth of the normal time and at most 1 s when won, a quarter and at most 2 s otherwise; the limits are round numbers, not tuned. Rated with it: 3715.0 [3709.0, 3721.0]; the match against 1.0 played `4cb09edb`. | **Keep** (fix). |
| 5o | Aspiration window opens at once for mate and tablebase scores (`9e1d5dbc`, `ddd1b1a1`, 26 Dec) | Our own finding while testing 1.1; opening a failed window fully is a textbook option. | Own limits: scores from 22,500 count as decided, and after 40 fails the side opens in any case; both come from our own counts, not from tuning. 700 positions with tablebases: 125M nodes against 365M. Not rated. | **Keep** (fix). |
| 5i | Fixes and speed work | Our own audits and timings. | Not listed one by one; see `git log v1.0..`. | **Keep.** |
| 5j | Piece-square tables of the hand-written fallback | Checked 24 Dec: the six middlegame tables of the first commit (`8a4a1db6`, 20 March 2026) hold the same 384 values as Tomasz Michniewski's published Simplified Evaluation Function. | Replaced on 30 Oct 2026 (`6c0fbd56`) by values fitted to our own positions starting from those tables, and re-fitted since. The network does not use them. The other weights of the fallback were not compared with published ones. | **Keep.** Credited since 24 Dec. |

Not merged by 12 Dec, so not in the review of that date: tuned stack 3c (an SPSA of the remaining literal constants) and the 8-bit (i8x4) version of the H1536 net.

## Clean-room rewrites that lost

Before this review we tried replacing the TT, the quiet history and the singular extension with versions
written from a behaviour specification alone. All three lost in testing (TT -7.9 Elo at long time control;
history -15.1 and -10.8 at short time control; SE lost at long time control). The review found why:

- **TT:** the rewrite replaced the soft age penalty with a hard "evict anything older" rule, which throws away
  deep entries from the previous move's search. Our later retune kept the soft penalty and changed only
  its size (it then lost a non-regression test; see 2a).
- **History:** a bonus 2-3x too small at depths 1-3, an additive shared table that blurred the sign the search
  reads, and a narrower "attacked" test. The current design is what a clean writer arrives at once those are
  fixed, so it is kept.
- **SE:** the rewrite changed how often extensions fire (17% of eligible nodes vs 7%) and allowed unbounded
  chains; the retune keeps the shape and changes values one at a time.

## Other components

Upcoming-repetition detection (`src/cycle.rs`) is our own implementation from a public description, and the Syzygy
prober (`src/syzygy.rs`) a clean-room one; how each was established is in their headers and `docs/syzygy-format.md`.
The kernels, trainers and data pipeline of the NNUE are our own. Its input weights chosen by material follow an idea
published by Triumviratus, in our own implementation (added after 1.0; see `CREDITS.md`). Training data
sources and licences are in `CREDITS.md`.

## Open items

These are not settled, and we do not claim otherwise:

- **TT same-key slack (2b):** its value, 4 plies, matches Stockfish's. We kept it because our grid found 2 and 6
  no better; it was not derived here.
- **Untuned literals (4e):** the depth limits and divisors listed in 4e still have the values they were given
  when each feature was written here. They were neither measured one by one nor compared value by value with
  other engines.
- **First correction-history weights (4h):** whether the original weights matched another engine was not
  checked; the current weights come from our SPSA.
- **Who first published** threat-indexed history (3a) and correction history (4h): not established; both are
  credited as published ideas used by several engines. The same holds for the "was on the main line" flag (5d) and the double singular
  extension (5k).
- **Singular values (3d, 5a, 5g):** TT-depth slack, verification depth, multi-cut return and negative extension have
  the values that matched one public engine of about 2020. We kept them because our own tests found nothing better.
- **LTC checks:** tuned stacks 3a and 3b were undone after 1.0 (5a). The batch including H1536 passed the post-merge LTC check at 60+0.6. The separate H1536 verification was withdrawn, leaving its individual LTC effect unmeasured. Merges stand unless a later test
  fails.

## How to report a problem

If you think something here is wrong or missing, please open an issue with the file and line.
