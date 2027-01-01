# What is the position worth without the move we just tried?

Research proposal, 1 January. Run a ceiling test before training. Leave both active projects running.

## One prediction after the first failure

At a null-window node the first move failed to beat alpha. Does **any other legal move** beat it? Predict that event once, from the parent and the identity of the failed move. A low probability could save work on every remaining move. A high probability could justify keeping the usual search even when the first result looks awful. Start with the savings side alone.

Imagine a position worth +80 because one move saves a hanging queen with tempo. If that move fails deeper, the +80 evaluation may still protect a dozen hopeless moves. In another +80 position five moves win. The same failure tells us much less. A scalar value cannot distinguish the two cases.

The useful simplification is mathematical. For a fixed set of move values, removing a move leaves the maximum unchanged unless that move was the unique winner. At a given threshold there are only three cases.

| Moves beating alpha | Does any survive removal of m? |
|---|---|
| Zero | No |
| One | Yes unless m is that move |
| Two or more | Yes |

So learn **two probabilities** from the parent, one for multiple winners and one for a unique winner other than m. Sum them. Implement as three mutually exclusive classes including no survivor, or use a direct binary head as a control. Feed the frozen parent's compact features, depth, alpha relative to eval, node context and a tiny embedding of m. A separate control sees only search features. Test the first result as an optional bound, never as an exact value. Cache a compact projection only if its cost pays, including TT eval hits where no parent activations exist. No inference for each sibling, move list materialization or child Q required in deployment.

A teacher needs at most two successful witnesses. Search at a fixed threshold until two distinct moves beat it or the candidates are exhausted. Two hits label **every** exclusion positive. A sole hit labels only its own exclusion negative. Zero hits label all negative. For the binary target alone, exclude the actual first move and stop on the first success. Exhausting negatives costs real work. Sample visited parents, keep the actual failed move primary and normalize any extra labels per parent. At live search depth a reduced move can fail even when deeper verification says it wins. Log that separately, since searching siblings cannot recover that move.

## What the archive says

I replayed [Rustduck's move scores](https://github.com/dukky/rustduck/blob/8cfe818b/tools/gen.py) with two archived quiescence evaluators. Pick the highest Q move with EMBED, set alpha to its Q, retain positions where that move's longer Rustduck score is at most alpha. Require five legal moves and absolute alpha at most 450. Use 1223-kb64a-full to predict the remaining opportunity. If forced to spend less on one quarter of these positions, how often would we touch a position with a winning alternative? Smaller is better. Ties get fractional weight.

| Forecast used to select the bottom quarter | Misses out of 643 opportunities in 2,358 failures | Of those, at least 60 units above alpha (192 total) |
|---|---:|---:|
| First move's longer score relative to alpha | 120 | 49 |
| Other net's maximum Q relative to alpha | 113 | 51 |
| Other net's second Q relative to alpha | 65 | 36 |
| Other net's maximum excluding the failed move relative to alpha | **55** | **26** |
| Picker's own second Q relative to alpha | 49 | 24 |

The effect is mostly in knowing the strength of the alternatives. A second net is unnecessary. With evaluator roles reversed the unrestricted and excluded forecasts miss 90 and 51. Shifting alpha by −50 and +50 gives 122 vs 54 and 69 vs 40 in the original direction. These are overlapping exploratory checks.

**The difficult control.** The chosen alpha makes the picker's own unrestricted forecast constant. Both nets are related. With fixed alpha zero and the first Q within 100 units of zero, 13 vs 5 misses out of 185 opportunities becomes 10 vs 9 out of 196 on reversal. On the outside judge subset at fixed zero without the proximity filter the bottom quarter is so easy that the difference is one miss or zero. No independent confirmation. The first-move label always comes from Rustduck. The outside judge only scores remaining moves.

The roots were selected from quick games, with 2k per move and near leaders rechecked at 60k, other scores capped. The picker has already seen every move's Q. These are neither live null windows nor a cheap predictor. Even 55 misses among about 590 affected positions is far too many to blindly stop. A quarter of positions need not represent a quarter of work. Reproduce with the local archive using `python3 scripts/diag/tail_risk.py ~/rustduck-data/tactical-rank-1229`. Bootstrap ranges condition on the selected thresholds and resample roots. Outside scores use a different scale so only their signs count.

## The decision experiment for Claude

1. Sample real non-PV null windows outside check after the first legal move fails, initially depths 3–8. Exclude singular verification, forced lines, mate windows and repetition-sensitive cases. Record the remaining subtree cost with nested savings counted once. Split by TT move presence and by first move type. Keep the picker lazy. If even removing **all** verified hopeless remaining work saves less than 15% of total nodes, park the leap claim. At 15% saved and 3% overhead the ideal speed factor is only 1/(1−.15+.03) = 1.14.
2. In isolated copies, compare ordinary and excluded searches at the same alpha and depth, then verify a sample two plies deeper with per-move searches. Preserve path history. [The limit harness](https://github.com/dukky/rustduck/blob/c25386be/src/limit.rs) can assign every move false from the unrestricted node verdict. That shortcut would hide disagreements here. Match by actual work saved against ordinary eval margin, history, first failure margin, TT and existing singular evidence. Include a shuffled control within depth and margin bands.
3. Test a free oracle in games at 25k nodes. For a negative forecast, reduce the remaining eligible late quiets one extra ply and keep normal full-depth verification on improvements. Leave checks, captures, first move, TT semantics and the static value alone. Also measure a separate optimistic arm that skips the rest when the isolated deeper search confirms no survivor, with no fabricated exact TT score or correction update. A weak reduction arm alone cannot disprove the ceiling. Prior blanket late reductions lost at LTC. If even the optimistic arm's paired 95% upper bound is below +20, stop this line as a leap. If only perfect skipping pays, demand a noisy test with errors concentrated on difficult nodes before training.
4. Only then fit on Rustduck self-play, split by game, resample after the policy changes visits, and compare at equal charged time against main and tactical survival separately and jointly. Require replication at 100k and timed CI SPRT before adoption. No Elo forecast from archive recall.

The [limit study](https://github.com/dukky/rustduck/blob/c25386be/docs/limit-test-2027-01-01.md) measured 1.52 times equivalent nodes for free skipping **plus** rescue at 5k. It never isolated this decision. This proposal compresses the decision to one question per failed parent. Its biggest risk is that the expensive misses are exactly where many alternatives look bad together.

[Singular extensions](https://journals.sagepub.com/doi/10.3233/ICG-1988-11402) motivate looking at the position with a move removed. Rustduck already does that selectively before extending a hash move in [search.rs](../src/search.rs). Here the trigger is an observed failure, the threshold is the live alpha and the action affects siblings. [He, Daumé and Eisner](https://www.cs.jhu.edu/~jason/papers/he%2Bal.nips14.pdf) separate pruning from selection in learned branch and bound. [Contextual sequence prediction](https://arxiv.org/abs/1202.2112) motivates measuring the marginal reward of continuing a list. Neither establishes chess strength.
