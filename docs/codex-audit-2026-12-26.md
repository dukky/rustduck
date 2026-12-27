# Rustduck correctness, process and speed audit

26 December 2026 · Codex · Reviewed main `5df51b41` and the proposed 1.1 build `0172b9e0`.

The recent strength gains look credible. The previous build clears the 3700
threshold even after removing the six weakest opponents from the fit. The
most useful change in research practice has been measuring the potential
upside of an idea before investing in it. The policy move-ordering and GPU
assistance experiments are good examples.

The first priorities are two reproducible correctness bugs and a discrepancy
between the documented merge gates and recent queue decisions. Both speed
ideas below still need measurement.

## 1. Correctness

### A cached tablebase loss survives a change to the fifty-move clock

Reproduced with real KQvK Syzygy tables on both reviewed builds. In this
position Black has only a king. Every legal move brings the clock to 100
without giving mate, so Black can draw.

```text
k7/8/8/8/8/8/7Q/7K b - - 99 1
```

To reproduce, call internal negamax at ply 1, depth 4 with a one-point
window and a history containing just the current key. Use [0, 1] on the
reviewed main and [−1, 0] on the candidate, as in the original tests.
Start with the clock set to zero. Change only the clock to 99, verify that
the key is unchanged, and search again. Clear the transposition table (TT)
and repeat at 99.

| Clock | TT on entry | Returned score |
|---:|---|---:|
| 0 | Empty | −24,999 |
| 99 | Retained from clock 0 | **−24,999** |
| 99 | Empty | **0** |

[Fresh WDL probes](../src/search.rs#L2183) require a zero halfmove clock.
The [earlier TT lookup](../src/search.rs#L2172) can return the stored upper
bound before reaching that check. [mate_fits_clock](../src/tt.rs#L42)
accepts scores below the mate range, which includes tablebase scores.
[Quiescence](../src/search.rs#L3072) uses the same guard.

Add the position as a regression fixture. Check direct and propagated
tablebase bounds in both search paths, including the opposite score sign.
Restrict cross-clock reuse when the bound no longer holds. The new 1.1 root
tablebase handling may limit the practical impact. The test demonstrates
an incorrect internal cutoff. No game loss or Elo cost was established.

### An early UCI readiness request can wait behind an infinite search

On main, send these lines together while the engine is starting up.

```text
position startpos
go infinite
isready
```

Search continued without a readiness acknowledgement. Sending `stop`
produced the following order.

```text
bestmove d2d4
readyok
```

The [input reader](../src/uci.rs#L50) answers immediately only when
[the search thread](../src/main.rs#L1576) has already set `ACTIVE_GO`.
Otherwise the reader can queue `isready` behind the infinite search. A GUI
waiting for `readyok` before sending its next command can hang.

Add a bounded integration test to [uci_go.rs](../tests/uci_go.rs) for
the startup burst and another for an already running search. Require
`readyok` before sending `stop`. Preserve ordering with earlier option changes.

## 2. Process

### Ladder sensitivity

The [3,000-game ladder](https://github.com/dukky/rustduck/actions/runs/51900858690)
for `4cb09edb` gave **3714.6 (self-tested, CCRL Blitz scale, not an official
CCRL rating)**. Refit the [logged anchor rows](../tests/ladder-log.jsonl)
with [the repository estimator](../scripts/ccrl_ladder.py) to reproduce the
following sensitivity check.

| Opponents retained | Games | Self-tested CCRL-scale | 95% interval |
|---|---:|---:|---:|
| All 15 | 3,000 | 3714.6 | 3708.9–3720.4 |
| 13 against whom Rustduck scored at most 75% | 2,600 | 3714.7 | 3708.8–3720.5 |
| Nine rated at least 3600 | 1,800 | 3712.4 | 3706.4–3718.5 |

The two weakest anchors had little effect on this run. Even the smallest
subset retained a lower bound above 3700. These are post-hoc checks on
overlapping games. Keep the registered sample and release decision for
`0172b9e0` separate.

### Merge gates

The [queue log through 0b4171f9](https://github.com/dukky/rustduck/blob/0b4171f9/log.jsonl)
records these merges from 22 December through the review on 26 December.

| Mode | Merges |
|---|---:|
| `speedup` | 23 |
| `nonreg` | 5 |
| `ltc` | 2 |
| `stc` | 1 |
| `ltc-nonreg` | 0 |

The five short non-regression merges were `corr-free-1222`,
`nnue-out-scale`, `audit-see-size-1223`, `double-se-1225` and
`aspiration-widen-1226`. The [development guide](development.md#L28)
specifies LTC non-regression for correctness fixes. The SEE size fix is
explicitly described as a correctness fix in the plan.

The [queue settings](../scripts/queue-settings.json) give short non-regression
10+0.1 with hypotheses [−5, 0] Elo and LTC non-regression 60+0.6 with
[−3, 0]. Passing one does not establish a pass at the other. Before the
next dispatch, reconcile the documented rule with the intended practice
and record deliberate exceptions alongside results. The log alone does
not establish the reason for each choice.

### Keep the roadmap usable

At review time the roadmap had grown to about 1,400 lines. Move dated
narratives to the archive and keep a short experiment register with the
hypothesis, expected gain, build, hardware, conditions, result, uncertainty,
decision and evidence that would reopen it. The [claims audit](claims-audit-2026-12-22.md)
shows why preserving the distinction between inconclusive and closed matters.

## 3. Speed experiments

### Reuse capture keys across move ordering

On vector-list builds, [quiescence](../src/search.rs#L3125) computes
approximate child hashes and prefetches table entries before ordering
captures outside check. It [repeats that work](../src/search.rs#L3151)
for searched moves. [Ordinary search](../src/search.rs#L2443) also
prefetches good captures before visiting them individually.

Preserve the early prefetch timing. Compare retaining keys alongside capture
records with recomputing them. Keep the [exact-key fallback](../src/search.rs#L1158)
for special moves and rights changes. Extra picker storage and memory traffic
could outweigh the saving. Check bench and evalhash, then compare interleaved
AVX-512 cycles per node against a frozen baseline and a duplicate control.
No speed gain has been measured for this proposal.

### Measure duplicated work across search threads

The [roadmap](../plan.md) reports the following eight-thread study.

| Threads | NPS speedup | Time-to-depth speedup |
|---:|---:|---:|
| 2 | 1.93× | 1.28× |
| 4 | 3.95× | 1.64× |
| 8 | 7.50× | 2.20× |

Throughput scales well. The smaller time-to-depth gains suggest repeated
work, though those ratios alone cannot quantify it. Sample cross-thread
visits by position, depth, search window and bound. Separate useful deeper
revisits from equivalent or shallower work before changing helper behaviour.
Judge any deliberate diversification by games as well as time to depth.

## 4. Recommended order

1. Add regression tests and fix the tablebase clock and UCI readiness bugs.
2. Preserve the registered 1.1 measurement and release criteria.
3. Repeat the planned Clover comparison on the current engine.
4. Reconcile queue modes with the written rules before the next relevant dispatch.
5. Continue exact speed experiments alongside the next net work.
6. Quantify redundant helper searches before redesigning them.

Track how self-play gains transfer to external opponents over successive
builds. Matched clocks, openings and pinned builds will make that comparison
more useful for allocating future testing time.

The reproduction tests ran in a temporary source copy. The review changed
no engine code, release candidate, running experiment or queue entry.
