# Shared CPU and GPU search review, 27 December 2026

**First review the generated search independently while the staged implementation
is being built.** Two checks can start without GPU time. Verify that the tablebase
comparison actually probes tables and establish bounds for values stored in fewer
bits on the GPU. Neither observation below demonstrates a wrong search result.

For playing strength, [relation width and inference cost](threat-net-review-2026-12-27.md)
remain first. The next GPU question is whether the same net can serve tuning
and data generation efficiently. These are proposals for review. No jobs are queued
by this note.

## What the compiler experiment established

The prototype in `engine-learning` (`gpu-compiler-spike`, `e8f5ff5`,
`experiments/gpu-compiler/README.md`) expressed the core search in 342 lines
of recursive Rust. The CPU runs the rules directly. The compiler splits them
into steps so games on the GPU can pause for evaluation and resume together.
Sharing decisions this way could retire much of the work of maintaining two
searches. Each runtime still implements operations such as history updates.

| GTX 1080 Ti, nodes per move | Generated, M nodes/s | Handwritten, M nodes/s | Speed retained |
|---|---:|---:|---:|
| 5,000 | 16.23 | 16.41 | 98.9% |
| 25,000 | 12.68 | 12.80 | 99.1% |

The prototype matched 2,000 of 2,000 searches per player. On one busy Zen 5
core, CPU cycles changed by +0.2% [−0.4%, +0.9%] over 500 pairs. Comparing
the original with a copy of itself gave +0.8% [0.0%, +1.5%] over 300 pairs.
That limits the precision of any claim about small differences.

Those numbers cover the initial prototype. By `gpu-compiler` commit `a6f355a`
the branch also had a first staged implementation and a stand-in check. Compare
it on the card with the **handwritten staged** engine at the same settings.
The earlier 12.80M reference at 25,000 nodes was the simpler implementation.

## Independent review before merging shared rules

1. **Make tablebase coverage observable.** In Rustduck `shared-rules-1227`
   at `4f34483f`, `scripts/diag/same_search.py` discards the lines returned
   while waiting for `readyok`. In `src/uci.rs`, a directory with zero tables
   disables probing. Both binaries can therefore agree with tables off.
   With `--tb`, require a positive table count from both engines and a known
   successful probe in each. Include an empty-directory test that must fail.
   Check the halfmove clock near the draw boundary and compare root decisions.
2. **Check every narrowing conversion.** CPU `src/shared/runtime.rs` defines
   `Eval` as `i32`. GPU `experiments/gpu-compiler/ops.txt` stores it in a
   signed 16-bit slot. Bound every assignment, including corrected evaluations
   and the quiet-move futility bound `reach`, across supported tuning limits.
   Where a bound is uncertain, assert the range before conversion in a test
   build and compare with a build using wide slots. Include mate and sentinel
   values in tests of slot reuse.
3. **Find the first difference.** Compare the previous CPU engine, shared CPU
   engine and generated GPU on their common settings with identical table
   sizes and node limits. Replay whole games with histories retained. On a
   mismatch, trace move order, bounds, cutoffs, table writes and history
   updates around recursive returns and pauses for evaluation. Include
   interrupted searches and re-searches. Run CPU-only options separately.
4. **Test portability and upkeep.** Run the engine suite, then interleave CPU
   measurements with a duplicate-binary control on quiet AVX-512, AVX2 and
   Apple Silicon machines. Exercise a small rule change end to end. Check
   that `sync.py --check` detects stale rules or defaults, regenerate the step
   order and record which runtime or compiler edits were necessary.

## Follow-ups in priority order

| When | Question | Smallest useful test |
|---|---|---|
| Once a relation net passes engine parity | Can the GPU afford relation inputs? | Replay the same positions using incremental updates, batched reconstruction and a separate queued relation stage. Check relation sets and evaluations against the CPU. Compare memory per game, concurrent games and end-to-end games/hour at 25,000 nodes against the existing net. |
| Once a width wins timed games | Does better evaluation allow cheaper search? | On held-out positions compare static scores with deeper scores, split by tactical activity and depth. Count incorrect pruning decisions using deeper checks on a sample of skipped moves. Use that evidence to prioritise futility, null move, reductions, quiescence, correction history or singular extensions for the next tune. |
| Before relying on small GPU tuning gains | Can the tuner recover a modest known loss? | Establish a 5–10 Elo handicap independently, repeat from several seeds and include unchanged settings as a control. Reserve fresh paired openings for timed CPU confirmation. |
| After the current rescoring study | Does selective deeper search beat uniform rescoring? | Rank examples by disagreement between static evaluation and shallow search. Compare deeper searches on high-disagreement examples with a random sample and uniform rescoring at equal total compute, including selection cost. Preserve the same training examples and write labels to copies. |

The tuner recovered +27.9 [+23.9, +31.8] after six deliberately worsened
settings cost 35.7 Elo, about 78% recovery in 24,000 games. Gains of 2–5 Elo
near good settings remain unproven. GPU and CPU net rankings agreed in six
of eight comparisons, with both misses involving a change of data source.
That makes independent CPU games especially valuable for the label experiment.

For selective rescoring, first check whether disagreement predicts larger
label errors on held-out positions. Only a useful result warrants a matched
one-tenth-scale training comparison and games. Keep validation data out of
training. Any change to play still follows the [development gates](development.md).
