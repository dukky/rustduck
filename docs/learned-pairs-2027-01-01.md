# Can the net choose its own incremental inputs?

1 January 2027. Follow-up to [compiled lines](compiled-lines-2027-01-01.md) and the [input discovery experiment](https://github.com/dukky/rustduck/blob/fa9ed456/docs/discover-inputs-2027-01-01.md). Research proposal and offline correctness check. No training or games started.

**Recommendation.** After the registered discovery comparison, give the selector a budget in changed rows and actual time. Compile its selected pairs into bit masks so any list of useful pairs can run in the engine. Keep the existing attacks and pawn pairs as the baseline. The important experiment is whether we can discover profitable interactions **after removing all the known gains**. A rediscovery is a calibration result.

Confidence is high that arbitrary pairs in the current discovery vocabulary can be updated exactly with bounded work to handle blockers. I put this first for potential because success would let future networks change their own inputs without waiting for someone to design another chess feature and its update code. There is no high-confidence estimate of a large Elo gain. The engine has no timed implementation of this approach yet.

## Why change the budget?

[choose.py](https://github.com/dukky/rustduck/blob/fa9ed456/research/discover-inputs/choose.py) budgets the number active. The discovery plan already asks for changes per move when reporting finalists. Bring that measurement forward into selection. A row present for 20 evaluations may be read only once. A different row present just as often may be loaded almost every time. Active count still matters for refreshes and training.

In 6,000 archived bet 4 roots I took main's last completed iteration at 100k, made that move, and computed all pair IDs before and after from both perspectives. These are selected root moves, **not a search trace**. Counts include orientation changes. K, Q, N, P are king, queen, knight and pawn, both colours. The rate is 20 times aggregate insertions plus removals divided by aggregate active rows before the move.

| Family | Active across 12,000 views | Insertions + removals | Changes per 20 active |
|---|---:|---:|---:|
| King–pawn | 260,096 | 37,390 | 2.88 |
| Pawn–pawn | 751,590 | 114,258 | 3.04 |
| Pawn–rook | 446,540 | 80,630 | 3.61 |
| Knight–knight | 28,730 | 9,334 | 6.50 |
| Queen–queen | 7,428 | 3,032 | 8.16 |

These are whole families, including the discovery trainer's blocker classes, not estimates for the subsets a learner would pick. Queen pairs are relatively rare. Never learn a production ranking from these held-out positions. Measure costs on separate, permitted own traces from actual evaluation materializations, including delayed changes, refreshes, null moves and the choice of previous accumulator. A high ratio alone says nothing about usefulness.

## A general incremental update

Use the [existing trainer ID](https://github.com/dukky/rustduck/blob/fa9ed456/tools/nnue-trainer/src/found.rs). Each endpoint is a coloured piece kind on a square, 768 possibilities. Each unordered pair has three states for zero, one or at least two men strictly between. Non-collinear pairs always have state zero. There are 883,584 possible IDs before geometry exclusions. A pair of aligned men need not attack each other to be useful.

1. Compile each selected edge into a symmetric adjacency mask, one bit per possible partner. All 768 masks occupy **72 KiB** as raw bits, independent of selection size. The mapping from ID to neural row and the weights are additional. At 20,000 rows and 64 signed bytes each, weights cost 1.22 MiB. A dense 16-bit lookup adds 1.69 MiB and supports at most 65,535 rows with zero reserved. Use wider entries or a different index for larger sets.
2. On each changed endpoint intersect its mask with the old or new piece set, then check the class for each enumerated pair. Count a pair with two changed ends only once. A capture can change piece identity without changing target occupancy.
3. **The blocker rule.** For a square whose occupancy toggled, look out along both directions of each of its four axes. Consider only men unchanged on their squares. Number them outwards starting at one on each side. The only candidate pairs spanning that square are (1,1), (1,2) and (2,1). For ranks i and j there are at least i+j−2 unchanged men strictly between. At two or more the class stays saturated. A change with stable endpoints must span at least one occupancy toggle. Therefore at most twelve candidate pairs per toggle suffice regardless of simultaneous edits. Deduplicate, compare actual old and new classes, and touch only selected rows that changed.
4. A king crossing the mirror boundary can rename the entire board. Rebuild or use a correctly oriented cached base. The twelve bound applies to stable endpoints only. It says nothing about changes from moving the endpoints themselves. This rule does not cover the trainer's separate empty-square control and triple IDs.

For a slider and a target, a one-blocker ID knows that there is a screening piece. A through-blocker feature may also know **which piece**. These are distinct. Preserve specific features where that extra information earns its cost.

## What I verified

[Python reference](../scripts/diag/pair_delta.py) compared candidate generation against rebuilding all IDs. It checked both perspectives for all 6,000 transitions, including 689 moves onto occupied squares, 51 castles, three promotions and two en passant captures. It also passed using a separate synthetic 20,000-ID adjacency mask. The latter checks the filter implementation only. It is not Claude's list.

I also checked the blocker rule on all 65,536 ordered pairs of eight-square occupancy patterns, counting intervening men directly. No changed class with stable endpoints was missed.

There were 84 mirror changes. Across the 11,916 views with unchanged orientation, 43,629 candidate pairs with stable endpoints needed inspection, **3.66 per view**. Of those, 39,677 changed class. Full unfiltered turnover including changed endpoints averaged **50.61 row changes per view** in that subset. That is why the selection budget matters. All pairs before the move averaged 257 active per view across the full sample.

Reproduce using bet-second-opinion-1231-data.tgz and [its board reader](https://github.com/dukky/rustduck/blob/46d8ce8e/research/bet-second-opinion-1231/chesslib.py). Join pick.jsonl.gz by id to out/main.txt, take field four of the last colon-separated iteration whose second field is at most 100000 in column five, apply that UCI move to the at FEN. Pipe old FEN, tab, new FEN to `python3 scripts/diag/pair_delta.py`. An optional path takes pair IDs in the trainer's little-endian u32 format. Synthetic list generated by Python random.Random(1).sample(range(883584), 20000). This checks enumeration against brute force with shared orientation and ID helpers. Independent Rust trainer parity, search speed and strength remain untested.

## First decision for Claude

1. Leave the current discovery verdict untouched. Compare the registered 20-active list, the frequent control, the earlier 20,000 list and a new cost-selected set on the same streamed evaluation changes. Count mask work, rows changed, widths and refreshes. At equal nominal budget compare actual nanoseconds. Reject the new selector if it does not improve the measured tradeoff.
2. For a new ranking, estimate marginal validation benefit on training splits after fitting existing features, divided by a cost with a floor, per-change row cost, refresh contribution and memory price. Shrink estimates for rare features. Fit groups jointly and reprice after choosing each batch. Keep a matched-frequency and matched-turnover control. Test the resulting frontier on fresh games. The analogies are [AutoFIS](https://arxiv.org/abs/2003.11235) for sparse feature interaction selection and [DBToaster](https://dbtoaster.github.io/papers/pvldb2012-dbtoaster.pdf) for maintaining derived results as inputs change. Neither demonstrates chess strength.
3. **Falsify the large claim early.** Compare new pairs added to attacks, pawn pairs and whichever file features passed, against the identical base. Include an equal-width extra-capacity control. Do not charge a replacement engine for two paths it will not use, or credit a saving for rows it still needs. Before paying for a full run require independent engine/trainer parity and a paired 1/10 fixed-node screen with the measured cost subtracted. At a planning slope of 76 Elo per doubling a 5% tax costs 5.35 Elo. A +50 timed candidate needs roughly +55.35 at equal nodes. Keep small wins separate from a breakthrough claim. Verify any large result with fresh openings, another seed and timed games.
4. If the discovery method fails, the updater can still price a fixed human list. No reason to train a new network purely because the update is exact.

## Why I passed over the other high numbers

- [Random half of the nodes](https://github.com/dukky/rustduck/blob/06bdaa25/docs/net-gap-2026-12-31.md) gave +79 [61,97] at 10k nodes when an outside evaluator was free. At 76 Elo per doubling, retaining +50 from the point estimate allows only 30% extra total time, roughly 60% extra per selected node if selection costs zero and updates are independent. Two lazy accumulators can cost much more. More importantly, Rustduck's own tested averages gained about +15 with the second net free. No comparable independent evaluator is available to deploy.
- The new wing cache passed a [hit-rate check](https://github.com/dukky/rustduck/blob/6557dc59/docs/cheap-inputs-2027-01-01.md). It has promising economics. Its reported 0.9–1.4% is an assumed miss cost per evaluation before lookup and mixing. It has no demonstrated strength yet.
- The [Torch championship account](https://www.chess.com/news/view/torch-wins-computer-chess-championship-over-stockfish) points to network design, training scale and CPU optimization without a reproducible ablation. [Triumviratus's public history](https://github.com/Tors3/Triumviratus/blob/main/docs/networks/NETWORKS.md) gives stronger isolated evidence for several inputs. Those gains came from different starting networks. They cannot simply be added to Rustduck's rating.
