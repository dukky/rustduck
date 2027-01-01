# Protect a quiet move that survives the opponent's captures

1 January 2027. **First search experiment I would run after the limit study.** Keep the feature work running. No new network, server booking or change to play. This is a proposal with a replay, not a measured Elo gain.

## The bet

When the normal first choices fail to cut, ask which of the remaining quiet moves still looks competitive after the opponent takes what they can. Reserve one extra ply for one such move that normal late-move reductions would search shallowly. Let the ordinary search verify it. This is an attempt to rescue good moves buried in the list, not a way to play the top move from a quick look.

**First test the full-information version for free.** At non-PV null-window nodes outside check, depth 5 or more, take the quiet non-checking moves that make it to reduction and would lose at least one ply. A shadow run in ordinary order defines this set for the diagnostic. Score them by full-window child quiescence from the mover's point of view. Record how often a move that deserved a deeper search was ranked first or second among those candidates. Compare with actual ordering, the child's existing static evaluation, history and a random choice within the same depth, rank and reduction bands. Verify a stratified sample of apparent misses AND negatives with a fresh unreduced search. The old logs alone cannot tell which moves main already saves.

For a playable version, process the candidates in normal order. At the first eligible quiet whose quiescence score clears the parent's alpha, take one ply off the reduction. Limit to one rescue per node. Keep the normal verification of a reduced fail-high. Earlier moves that already cut end the search as usual. No additional pruning and no priority over the hash move. **The first to clear a threshold is different from the best of the list.** Test how much the implementable rule retains before coding a more elaborate shortlist.

## Why now

The [limit study at 2d1661e7](https://github.com/dukky/rustduck/blob/2d1661e7/docs/limit-test-2027-01-01.md) shortened its schedule before running the real signals. Its [logged fits](https://github.com/dukky/rustduck/blob/2d1661e7/research/limit-test-0101/results/fit.txt) measure held-out log loss for predicting whether a move beats alpha. Lower is better. The columns are cumulative.

| Logged group | Node information | Add child evaluation | Add quiescence | Also add 100-node search | Share of last two steps from quiescence |
|---|---:|---:|---:|---:|---:|
| Later moves, null window, outside check | .0857 | .0731 | .0570 | .0517 | 75% |
| Same, depth 3+ | .0566 | .0494 | .0394 | .0358 | 74% |
| Same, depth 5+ | .0448 | .0400 | .0335 | .0312 | 74% |
| First moves, null window | .4609 | .3898 | .2912 | .2513 | 71% |

The depth 5+ share is (.0400 − .0335) / (.0400 − .0312). These are nested groups, not independent replications. The fits include captures and moves never reduced. Only 1.14% in the depth 5+ group were labelled positive. Most improvement may simply classify easy negatives. Moreover the logs use the oracle's node result to label moves false at fail-low nodes. Check candidate moves individually in the follow-up. Another static margin looks unpromising (OpenBench 153–155). The incremental question here is what survives tactical replies.

The noisy oracle's +117 [87,148] at 5k nodes uses several interventions and the best setting of three on the same openings. A real predictor with the same average log loss can fail on all the expensive decisions. The +417 hindsight arm also lets an extra search two plies deeper nominate the root move. Neither number estimates this proposal. Even doubling ordinary search was +198 at that budget.

## Replay of archived move scores

I replayed the stored full-window quiescence results for each legal move in [tactical-rank-1229](https://github.com/dukky/rustduck/blob/adf133ca/docs/tactical-rank-1229.md). Exclude roots in check, checks, captures, promotions and roots with fewer than four eligible moves. Define a critical quiet as one beating **every other legal move**, including captures and checks, by at least 0.05 on the judge's 0–1 scale. Ties at the shortlist boundary are shared in expectation.

| Judgement | Critical roots | Eligible moves, mean | Random two | First by Q | First two by Q | Older net's first two |
|---|---:|---:|---:|---:|---:|---:|
| Rustduck archive | 485 of 3,560 eligible | 30.0 | 7.45% | 57.0% | **74.85%** | 70.14% |
| Stockfish 17.1 archive | 87 of 465 eligible | 32.8 | 6.45% | 48.28% | **66.67%** | 59.77% |

The [own labels](https://github.com/dukky/rustduck/blob/8cfe818b/tools/gen.py) came from 2k nodes with near leaders rechecked at 60k and remaining scores capped. The [outside judge](https://github.com/dukky/rustduck/blob/adf133ca/tools/rank/judge.py) used 50k per move on 500 of the same 3,766 roots. The outside result is a second judgement on a subset, not fresh games. The score scales differ. With no five-point requirement, the best quiet when globally best was in the top two 57.2% and 64.9% respectively. These figures describe recall conditional on a good quiet existing. They do not measure precision, nor any gain over main's live picker.

**A useful negative result.** Where the leading quiet beat the second by at least 60 internal units on Q, it was still five points or more worse than some legal move on 330/734 own roots and 24/84 outside roots. Never let a wide Q gap authorize dropping the rest.

## Paying for it

- A full probe of every move would be expensive. For a non-checking child, normal quiescence outside exceptional returns has a floor at the child's corrected stand pat. Negating gives a ceiling for the mover. If that ceiling cannot clear alpha, skip the **probe**, never the move. Reuse the engine's own node entry semantics for draws, table bounds, terminal cases, stale scores, scaling and correction. Raw NNUE alone is not that bound. Preserve all history and repetition context. A child null window [−alpha−1, −alpha] answers the threshold question. Do not use the result as a bound on a deeper search.
- The threshold idea is related to [early stopping in top-k retrieval](https://www.cs.ucr.edu/~vagelis/classes/CS242/publications/fagin%20jcss03.pdf) and [uncertainty in chess search](https://staff.ru.is/yngvi/pdf/BjornssonMSJ00.pdf). The engine-specific opportunity is that [Rustduck already reads the child evaluation](../src/search.rs) for quiet reductions. Count every extra node, materialization, make/undo, table effect and repeated capture. If probing 1% of baseline nodes at a mean three additional nodes each, the gross node bill is 3%, before any deeper verification. Measure elapsed cost too.
- **Harness warning.** In [limit.rs](https://github.com/dukky/rustduck/blob/2d1661e7/src/limit.rs), setting LtSrc to 1 does not turn the combined arm into a real predictor. Node information for null moves, singular decisions and root ordering still uses oracle truth when enabled. Even a reductions-only invocation still does uncharged oracle work in node/list. The logged Q view uses a fresh repetition vector and a small engine also used for 100-node searches. Use a separate clean path in main for paid games. Compare a probe that only warms tables, the same number of rescues selected by static evaluation, and the Q rule. Freeze on development openings, then test fresh paired games. No oracle or outside labels in play or training.
- **Suggested stop rule.** First demand a clear improvement in recovering genuinely missed quiets over the best cheap comparator at matched rescue counts. Then test the real Q rule with probe cost waived and depth paid. If the upper 95% bound is below +15 Elo at 25k, drop the big-leap claim. Require a repeat at 100k before optimization. A +50 timed claim needs timed evidence at target clocks. If the free rule works but probes cost too much, then consider predicting only the tactical reversal with an auxiliary readout. Never change the static value to incorporate the forecast.

## Reproduce

Use [quiet_survivors.py](../scripts/diag/quiet_survivors.py) with the archived tactical-rank-1229 directory containing pos.txt, judge.txt and net-values-and-census.tgz. The only extra file is the project's stdlib board reader. From the repository root run the following with the archive directory in DATA.

```sh
scratch=$(mktemp -d)
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > "$scratch/chesslib.py"
PYTHONPATH="$scratch" python3 scripts/diag/quiet_survivors.py "$DATA"
```
