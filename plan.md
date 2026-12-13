# Rustduck roadmap

Rustduck (called rustfish until 12 December 2026) is a no-dependency Rust chess engine. This file is the
current roadmap: where the engine stands, what is running, what comes next and the known problems. It is
kept short on purpose. The full dated working log up to 12 December 2026 (every result, decision and
incident, verbatim) is in [`docs/archive/plan-log-2026-12-12.md`](docs/archive/plan-log-2026-12-12.md).

How changes are tested and merged: [`docs/development.md`](docs/development.md). Net experiments:
[`docs/nnue-experiments.md`](docs/nnue-experiments.md). Raw results: `tests/*.jsonl`, `net/chain.json` and the
`queue-state` branch. Live state (current test, queue, results, strength chart) is on the dashboard,
**https://rustduck-dash.dev.duk.im**. Update this file whenever work starts, lands or is closed; add dated
detail to a new log file under `docs/archive/` rather than growing this one.

_Last updated: 2026-12-12 22:40 (UK)._

## Status

| | |
|---|---|
| Strength | **3690** (self-tested, CCRL Blitz scale; not an official CCRL rating). Our own ladder of 2026-12-12 22:27: 440 games at 120+1 against 11 engines with published CCRL Blitz ratings (3487 to 3773), fitted to that scale; 95% interval 3676-3704; main `c4d4828`; time control scaled to CCRL's reference machine. Rustduck has not been tested or listed by CCRL. History in `tests/ladder-log.jsonl`. |
| Targets | Places on the CCRL Blitz single-CPU list, compared with our self-tested CCRL-scale number (`scripts/ccrl-targets.json`): 3400 (reached 6 Nov), top 100 = 3506 (reached 13 Nov), **next 3700**, long term top 10 = 3751. |
| Net | H1536 on the gen 18 recipe (merged 12 Dec, STC +11.9, LTC +33.3): (768 inputs x 16 mirrored king buckets -> 1536) x 2 -> pairwise head -> 8 output buckets. Trained on our own self-play plus Leela Chess Zero test80 data (ODbL; see `CREDITS.md`). |
| Search | PVS alpha-beta with aspiration windows, TT, null move, reverse futility, futility, LMP, LMR, ProbCut, singular extensions, IIR, SEE, history tables (quiet, capture, continuation, correction), cycle detection, Syzygy probing, Lazy SMP. Tunables SPSA-tuned in stacks (latest 3a and 3b, 12 Dec). |
| Against Clover 9.1 (benchmark only) | 12 Dec on CI: -45.9 [-60.3, -31.6] at 200k nodes each (was -94.8 on 11 Dec, -115 on 4 Dec); -93.4 [-107.2, -80.0] at 10+0.1. At equal time the gap splits roughly evenly between speed (Clover searches ~1.67x more nodes per second) and search efficiency (we need ~1.68x the nodes to reach the same depth). Static eval alone is level or better on neutral positions. |
| Compute | GitHub Actions plays every test game and the ladders; one desktop (Ryzen 9600X, GTX 1080 Ti) runs training and local tuning; a laptop is used occasionally. GPU time is not free: a net job runs only with a stated expected gain. |

## Release: Rustduck 1.0 (Sunday 13 December 2026)

Owner decision 11 Dec: first public release this weekend, at whatever strength main reaches.

- [x] Rename to Rustduck (crate, binary, UCI id, repository `dukky/rustduck`, docs, scripts; 12 Dec).
- [x] Tuning options hidden in default builds (`--features tune` shows them).
- [x] Public-facing cleanup: README, this roadmap, dashboard (new URL https://rustduck-dash.dev.duk.im).
- [x] Last release-candidate tests decided: H1536 i8x4 net merged 12 Dec 21:14 (STC +6.5).
- [ ] Code freeze Sun ~12:00 (queue paused after the last decided test).
- [ ] Release-candidate ladder on CI (~1 h 05 min): queued at the front for tonight, right after the i8x4 STC, on main as it then stands (time management `TmBasePct` 107, Hash 256 default, i8x4 if it merges); its self-tested CCRL-scale number is the published one. Tuned stack 3c ran after it and was rejected (13 Dec 00:02: -2.64 [-6.02, +0.75], 10,944 games), so **3690 [3676, 3704] on `c4d4828` is the 1.0 number** (everything merged since is docs/CI only; bench 177847).
- [ ] Merge `release-docs` (up to date with main at 22:50 12 Dec: provenance 4r i8x4 net, 4s TM x1.07, 4t Hash 256; release notes and README say Hash 256 and the 3690 ladder; still to do at the cut: 3c's item if it merges, the RC placeholders, version 1.0.0) (provenance review refresh, `docs/release-notes-1.0.md`): add everything merged since 11 Dec to the provenance review (H1536, stacks 3a/3b, FtStore i10, 512-bit head L1, 32 MB eval cache, plus i8x4 if it merges), fill in the ladder number and the bench signature, label strength as self-tested CCRL-scale (not an official CCRL rating), `Cargo.toml` version 1.0.0.
- [ ] Tag; `release.yml` builds the binaries (second dry run on `2b4f3c9` with the i8x4 net, run 49035811824: all 7 builds pass UCI/perft/bench; first dry run 12 Dec 17:00, run 49001334013: all 7 builds pass UCI/perft/bench; a v4 build is only +0.5 to +2.5% over v3 on 6 AVX-512 runners (median ~+0.7%), so no v4 download).
- [ ] Testers section in README + release notes: ratings measured single-threaded (Threads=1); Lazy SMP up to 32 threads (4T +80 vs 1T, self-play STC; 8T unmeasured); Hash up to 2048 MB (checked 12 Dec: 2048 MB allocates in 0.1-0.5 s, clears in ~0.1 s; Hash 256 vs 64 match on the desktop); x86-64-v3 for CPUs since 2013, v2 fallback (SIMD is picked at run time either way); Windows large pages not used yet.
- [x] Lichess bot redeployed 12 Dec 17:12: main ec6f51d + the Black book fix (bot-only branch `bot-deploy-1212`, never on main). Redeploy again on the 1.0 tag.
- Measured 12 Dec (desktop, self-play): Hash 256 vs 64 at 30+0.3 -13 +-17 (320 games): no difference, nothing breaks at large sizes. 8 threads vs 1 at 5+0.05 (40 games each, quick look): Rustduck +179 +-38, Clover 9.1 +127 +-40 (its CCRL 8CPU entry is +45 over 1CPU; engines near 3677 gain a median +42 on CCRL, IQR 36-52). Estimate for a CCRL 8CPU entry: about +45 to +65 (~3720-3740). Longer runs (2 h each at 10+0.1) to do when the desktop is free.
- 1.0.1 candidates: Windows large pages (try VirtualAlloc MEM_LARGE_PAGES, fall back silently; Linux huge pages measured +4-6% NPS).
- Open owner decisions: the Lichess bot's Dokku app name (`rustfish-bot`, server-side only; the Lichess account is already `rustduck`); when to drop the old dashboard URL alias.

## Running now (12 Dec evening)

| Resource | Doing | Next |
|---|---|---|
| CI | LTC verify of tuned stack 3a (from 13 Dec 00:02) | then the LTC verify of 3b; a failed verify means a hand revert before the release |
| Desktop GPU | idle by policy | post-release only with a stated expected gain |
| Desktop CPU | Clover loss pipeline and local screens as needed | post-release search screens (200k nodes, 2000 games, pass >= +8, then STC) |
| Laptop | owner's machine; used only when the owner says so | - |

## Results of 11-12 December (compact; details in the archive log)

- **Merged:** H1536 i8x4-grid net (QAT, STC +6.5 [2.1, 10.9], 6336 games; +9.6% NPS on Zen 5), time management base allocation x1.07 (`TmBasePct`, LTC +5.5 [1.4, 9.5], 6120 games), Hash default 64 -> 256 MB (CCRL's default; bench identical), g18 net (STC +6.0), search coupling history (+2.6 STC, LTC +1.2 inconclusive, kept), tuned stack 1 (+5.2), H1536 net (STC +11.9, LTC +33.3), tuned stack 3a (+4.8), tuned stack 3b (+2.6), i8 FT storage path (non-regression), FtStore i10 (exact, Zen 5), 512-bit VNNI head L1 (exact, +3.9% Zen 5), eval cache 8 -> 32 MB (exact).
- **Ladders (self-tested CCRL-scale):** 11 Dec 3663 [3648, 3678] (first ladder with the time control scaled to CCRL's reference machine; new baseline); 12 Dec 3677 [3662, 3692] with H1536; 12 Dec evening 3690 [3676, 3704] on `c4d4828` (+ i8x4 net, TM x1.07, Hash 256): release-candidate number unless 3c merges.
- **Rejected or closed:** tuned stack 3c (STC -2.6, 13 Dec); tuned stack 2 (STC -3.7); g21 net (12 epochs; +2.6, not passed); g17 net (+0.5); i8x4-rounded g18 (-6.4: rounding costs at H1024); FT clip for i8 (costs ~1% val); `bot-time-fix` (low-clock caps cost strength; redesign later).
- **Research closed under pre-set kill criteria:** H512 distillation (no faster than H1024 in the engine); learned LMR safety rule (1.7% precision); learned time management (+2.8% vs a 10% bar); eval-uncertainty-scaled margins (error only weakly predictable, Spearman ~0.3); drift-position suite as a screen (does not predict SPRT results; kept as a diagnostic). Lesson repeated: fixed-node move-choice screens cannot resolve small search changes; games are the screen.
- **Diagnosis:** node map: the gap to Clover is a fixed ~2x node cost in the shallow tree (depth <= 8), not deep branching; Elo per node doubling is the same for both engines. Clover-loss analysis: 86% of decisive mistakes are positional, ~80% in the opening or early middlegame; ablations point at futility, LMP and LMR for late quiets. Rule of thumb: +10% NPS ~ +9 Elo against peers.
- **Data efficiency:** loss-based data selection A/B: selected arms are worse on validation (+1%); CI SPRTs deferred until after the release.

## Next: post-release search order

Screen each at 200k nodes (2000 games, with a dummy control arm where the measurement is fixed-node), pass >= +8,
then STC [0, 3] and an LTC verify.

1. History-aware futility and LMP for top-history quiets (`FutilityHistMul`, `LmpHistMul16`; stack 2 set them and failed, so screen fresh).
2. Late-quiet pruning at depth 1-3 and LMP up to depth 5-6 with growing limits.
3. Less reduction for moves 2-4 at PV nodes near the root, and for moves that scored close to best in the last iteration (the root under-searches the second-best quiet).
4. Qsearch delta pruning in eval units (the first `qs-futility` screen used SEE-table piece values, smaller than the net's scale).
5. Aspiration window sizing and shallower fail-high re-searches; null-move margin at expected all-nodes.
6. Count each node once (`node-count-once`, bench-only; merge as a non-regression when no fixed-node SPSA is running).
7. Speed: H1536 inference is ~47% of time; remaining exact x86 gains are small. Re-run Clover at 60+0.6 to see how the gap scales with time.

## Next: post-release process ML (12 Dec)

Classic ML aimed at the development loop, not the engine: spend fewer games per decision and pick better
experiments. Acceptance stays with the SPRT; none of these may accept or reject a change on its own. All are
stdlib Python or Rust (no dependencies). Order by expected Elo/hour:

1. **SPRT variance reduction (regression adjustment, CUPED-style).** Use covariates the change cannot affect
   (per-opening-pair difficulty estimated from past matches, colour) to cut the variance left after pairing
   and pentanomial scoring. Replay offline on stored SPRT games first; no runner time. Kill: < 10% fewer
   games for the same error rates, or any replayed false-accept/reject rate above the current SPRT's.
2. **Per-change SPRT outcome model.** Logistic regression on cheap pre-queue features (change category,
   bench node delta, diff size, retry of a similar idea, fixed-depth EBF / first-move cut rate) to sharpen the
   per-mode base rates `queue.py rates` already uses, for queue ordering and bound choice only. Data: ~1,580
   SPRT runs plus `log.jsonl`. Kill: no gain in held-out log-loss over the per-mode shrunk base rate on the
   most recent ~20% of runs (the drift suite already failed as a screen, so expect this to be close).
3. **Gaussian-process tuner for 1-4 parameters.** For new margins or TM constants, where SPSA is wasteful.
   Kill: not reaching SPSA's result in fewer games on a replayed past tune.
4. **Readable decision trees on lost positions.** Fit shallow trees over position features on Clover-loss and
   ladder-loss positions (shallow choice != deep choice) to find feature regions where we lose; output is a
   hand-written search idea that goes through the normal screen and SPRT. Kill: two rounds of trees that only
   find regions already named by the Clover-loss analysis.

**Closed: ML models inside the engine.** Secondary small nets, trees, SVMs and linear classifiers for
ordering, pruning safety, uncertainty or TM have each lost to the main net plus hand-tuned rules
(policy-order v0, LMR safety 1.7% precision, uncertainty head, learned TM). Either the signal is weak or the
main net is cheap enough to beat any front-end filter. Reopen only with a new signal the main net cannot provide.

## Short, medium and long term

- **Short term (to 3700 self-tested CCRL-scale):** release 1.0; then the search order above. Each search merge should be checked at LTC, since STC self-play gains have transferred to the ladder at well under face value.
- **Medium term (owner, 11 Dec): one novel edge rather than data scale.** Programme: a selectivity overhaul aimed at the shallow-tree overhead (node map, Clover-loss positions as diagnostics). The eval-uncertainty core was tested and is small in its first form; revisit only with a new signal.
- **Nets:** recipe science before bigger nets (owner, 7 Dec). Bigger or longer runs on the current recipe have stopped paying except H1536 (which pays at long time controls). Candidates: loss-based data selection (CI SPRTs), i8x4 grid nets via QAT, better ordering of near-equal positions. Every finished net goes through the CI net gate or STC; validation loss has misranked nets three times.
- **CPU-trainable nets (owner, 12 Dec; to pick up after the release).** Measured 12 Dec on the desktop: our CUDA trainer is 1.6-1.9x bullet's speed on the 1080 Ti at our shape (`~/agent-runs/bullet-bench`); our CPU trainer at H1536 with the head does 32.6k pos/s (~24 days for a production run), at H512 with the head 121k, H512 plain ~2.2M. The CPU's limits: the AdamW write-back of the whole FT every batch (bound by the single-CCD fabric link, ~31 GB/s writes), FT row gathers once the FT outgrows the 32 MB L3 (~3M FT weights, e.g. kb8m x 512), and the head, which our CPU trainer runs at ~1-2% of peak (per-sample GEMVs). Speed model fitted to past runs: per 16384 batch ~7.8 us x H + 1.3 ns x FT weights, plus a spill penalty past L3. Two shapes:
  **Parked 13 Dec 00:07 (owner: more effort than wanted for now).** Speed comparison done (table in the 12 Dec trainer note above: ours vs bullet at H512/1024/1536, with and without factoriser and `--half`, all 1.6-1.9x). Not done: the validation-loss comparison (same 250M positions, 4 epochs, H1536 production shape, bullet's own example at our shape scored with our loss on 200k `val-current` positions, since bullet has no validation yet) and the CPU-net sweep + quality runs below. Ready to resume on the desktop: `~/agent-runs/bullet-bench/` (bullet built with `rd_bench`, `rd_bench_nf`, `rd_quality` examples; `qconv.sh` (bulletformat conversion, ~15 min), `qrun.sh` (both GPU runs, ~45 min), `cpunet.sh` (CPU sweep + 2 runs, ~1 h); `val200k.bin/.txt`), data `/mnt/d/bullet-quality/train.bin` (250,348,583 shuffled own self-play positions). Lessons: E: dropped out of WSL mid-run (Windows still saw it), so use D: or `/`; pipe with large reads (`dd bs=4M iflag=skip_bytes,count_bytes`), since 32-byte reads over drvfs ran at ~2k pos/s.
  1. **kb8m x H512 plain (no head):** trainable today at ~2.2M pos/s (1B positions in <10 min); gens 4-7 had this shape. Estimate (from short-recipe shape tests and gen deltas, not measured): 50-100 Elo below the current net on equal data, minus 30-50 back from engine NPS. Use: a second lane for cheap recipe experiments. First check: the 12 Dec CPU runs (`cpunet.txt`: speed sweep of kb8m-512, kb16m-256, kb16m-512, kb4m-1024, batch 65k, and 4-epoch val-loss runs vs the GPU H1536 run on the same 1B positions).
  2. **g18 shape (kb16m x H1024, pairwise, 32 -> 32 head) after a CPU head fix:** group each batch by output bucket and run one GEMM per bucket instead of per-sample GEMVs. At >= 20% of peak the head costs ~0.5 us/position and the FT becomes the limit: ~0.5M pos/s (0.35-0.4M at 10% of peak), ~1.5-2 days per full net vs hours on the GPU. g18 was main until 12 Dec (H1536 beat it by +12 STC / +33 LTC), so this is a near-competitive net without the GPU. Trigger: the GPU becomes the bottleneck for nets, or a second net lane is wanted. First step: build the bucket-grouped CPU head and measure pos/s alone (no Elo needed for the speed claim).
- **Long term:** CCRL Blitz top 10 (3751). Multi-thread strength (CCRL 4-CPU list) once single-thread work slows. Background in [`docs/long-term-plan.md`](docs/long-term-plan.md).

## Known problems

- **Self-play vs ladder:** STC self-play gains have shown at roughly 0.3-0.5x on the ladder. Weight LTC results over STC.
- **Anchors near the top:** the ladder's anchors reach 3773; add stronger anchors before the ladder passes ~3720.
- **Validation set:** `val-current.bin` still points at the November set; make a fresh held-out set before the next net is judged on validation loss (`docs/nnue-experiments.md`, "Validation sets").
- **Fixed-node tests count nodes twice** at the negamax-to-qsearch handover (~16% of counted nodes) until `node-count-once` merges; fixed-node budgets and peer comparisons are skewed by that much.
- **Time management** is tested at 60+0.6 and 10+0.1; CCRL also plays 40/15.
- **Lazy SMP** is merged (+80 at 4 threads vs 1, STC) but not tuned for strength at 4 threads.
- **Bot merges skip `ci.yml`**; the merge queue runs the same checks itself.
- **Desktop disk:** keep >= 20 GB free; finished experiment data goes to archive drives.

## Process

`main` only moves through an SPRT against the current `main` (merge queue, pentanomial LLR, pinned SHAs);
absolute strength comes from our CCRL anchor ladder logged by CI. Rules that came out of the log:

- Net experiments follow `docs/nnue-experiments.md`: one variable, every run logged including failures.
- No strategic pivot on a sample that cannot support it. One confounded run is a hypothesis, not a verdict.
- Every ladder anchor's score is sanity-checked against its neighbours.
- README.md's strength line is updated with every ladder, in the same commit as this file's Status row.
- Other engines are benchmarks and sources of broad ideas only; no code, formulas or constants are ported. Provenance: [`docs/provenance-review.md`](docs/provenance-review.md), [`CREDITS.md`](CREDITS.md).

## Process audit (planned items and their triggers)

Planned work that slipped in the past is kept here with a trigger, and re-checked at every milestone.

| Item | Origin | State | Trigger |
|---|---|---|---|
| More king buckets (16 mirrored) | 26 Nov | done (gen 13 shape) | - |
| Wider head L1 (32) | 26 Nov | done (gen 13 shape) | - |
| Threat inputs | 12 Nov | closed 4 Dec: the loss gain equals gen 8's at -22% NPS | reopen if int8 threat rows cut the cost |
| Clover per-node gauge | owner cadence 21 Nov | last 12 Dec: -45.9 at 200k nodes | after every net merge and every ~3 search merges |
| `history-bonus-linear` 224*d | 20 Nov | rejected 5 Dec (+0.2 at the cap) | - |
| Quiet SEE prune margin 20*d^2 | provenance audit 26 Nov | not run | with the post-release pruning work |
| `lmr-protect-linear-r2` LTC | 25 Nov | deferred (STC -2.2; needs re-plumbing into fractional LMR) | only if CI is idle |
| Endgame eval scaling (`Rule50Div`) | 27 Nov | merged at LTC +6.2 | add `Rule50Div` to a future SPSA group |
| Lazy SMP | 20 Nov | merged 27 Nov | 4-thread tuning when the 4-CPU list matters |
| More than 16 king buckets | 27 Nov | untested | a cheap reduced-scale arm if the data grows |
| CPU-trainable nets (kb8m x 512 plain; g18 shape with a bucket-GEMM CPU head) | 12 Dec | measured speed only (see Short, medium and long term) | GPU is the net bottleneck, or a second net lane is wanted |
| H1536 i8x4 (QAT) net | 12 Dec | STC running | release candidate |
| 512-bit head L1 and FtStore i10 | 12 Dec | merged | - |
| Loss-based data selection CI SPRTs | 12 Dec | deferred | after the release |
| Fresh validation set | 10 Dec | not done | before the next net is judged on val |
| Bot time-management redesign | 10 Dec | not started | cap only genuine overspends; after the release |
