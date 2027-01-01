# Let the position write the weights of the evaluator

Research backlog, 1 January. This is a proposal for a new family of incremental evaluators. The current data and factorisation work comes first.

## The change

Rustduck already spends the time to construct 512 signed sums of attack and defence features per perspective. Treat those 512 numbers as **two 16 by 16 matrices**. Each active relation adds a learned matrix to each layer. A move removes the contributions of the relations that disappeared and adds those that appeared. The board now determines the weights of the next two layers. Train the table for this use.

    W1, W2 = reshape(sum of active relation rows)
    q0 = projection of piece accumulator into 16 channels
    q1 = clip(q0 + scale1 * (W1 × q0))
    q2 = clip(q1 + scale2 * (W2 × q1))
    value = ordinary head with access to q2

Use both perspectives. Start with one query per perspective. A shared projection can select channels directly in the first screen. Keep the ordinary attack path and let the two paths share the same sums in the first arm. Also try a dedicated table in a quality ceiling arm to measure the cost of that sharing. A 16-wide matrix is an engineering starting point. Increase the number of reads by reusing the matrices before increasing the row width.

Suppose one query represents pressure near a king. One learned matrix can connect that pressure to a defender. The next can connect the defender to a second piece it must protect. This is a possible learned computation. No square identity or legal continuation is guaranteed by a 16-dimensional bottleneck.

Expanding the two matrix products without clipping gives a sum over **ordered pairs of relations** acting on the query. Matrices can pass distinct signals from one channel to another. With 19 active relations, the expansion contains 361 ordered terms, including self terms. Two small dense products compute their factored sum. With nonlinearities, each read conditions the next. Going deeper does not require identifying and updating every changed path through the graph. The sums stay incremental, and the short sequence of matrix products is recomputed at evaluation.

## Why this deserves a ceiling test

The existing pairwise activation multiplies fixed partner channels. The [factored-pairs proposal](bets-review-pairs-2027-01-01.md) combines endpoint embeddings. Here the position changes **which channels communicate at each layer**. The [piece-state study](https://github.com/dukky/rustduck/blob/piece-states-1231/research/piece-states-1231/README.md) found only +1.5% [0.0,2.9] on its main metric for combining edges at each piece. It stopped before testing the next propagation round. Losing exact piece identity is a serious risk here. A board-wide compressed state buys cheap depth at the expense of that identity.

[Linear attention](https://arxiv.org/abs/2006.16236) and [fast weight programming](https://proceedings.mlr.press/v139/schlag21a.html) motivate the additive matrix. [End-to-end memory networks](https://arxiv.org/abs/1503.08895) motivate querying it repeatedly. The [earlier objection](where-search-pays-2026-12-31.md) to a single fixed read is correct. If the query is constant, the first matrix product folds into lookup rows. The position-dependent query and second read are essential experiments. This design uses full learned row contributions to signed matrices and omits attention normalization. It is a restricted dynamic network.

## What I checked

The [reference calculation](../scripts/diag/dynamic_layers.py) used the shipped rows as arbitrary numerical fixtures. On the final move of the first 1,000 eligible archive records, both perspectives matched independent summation and undo exactly, averaging 6.525 changed rows per side. The script gets changed features by differencing rebuilt lists. It tests the representation, not the engine's fast update code. Its query, shift and clipping are arithmetic fixtures. No chess-strength inference follows from those outputs.

From the repository root, with the archive available locally:

```sh
scratch=$(mktemp -d)
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > "$scratch/chesslib.py"
PYTHONPATH="scripts:$scratch" python3 scripts/diag/dynamic_layers.py ~/rustduck-data/bet-second-opinion-1231-data.tgz
```

Two perspectives require 1,024 scalar multiply-accumulates for two reads, plus query and output work. The 2 KiB of i16 sums already exist. Extra loads, horizontal reductions, activation scaling, dependency chains and changes in head sparsity all cost time. With 16 terms, i16 weights and queries bounded by 127 the worst absolute dot product is 66,584,576, within i32. Check accumulation bounds again for each trained export. Keep a fixed perspective convention, reset correctly on mirror changes and make each read a pure function of the board.

## First decision experiment

1. Fix the training split, equal position count, ordinary input families and two seeds. Compare ordinary NNUE, an equal-cost fixed MLP seeing the sums, one dynamic read, two dynamic reads, and four reads with tied weights. Add a fixed-query control and a dedicated-matrix arm. Use a synthetic ordered two-link task with fresh combinations and unrelated edges to check the instrument. If the ordinary net solves the plant too, the plant cannot distinguish the architectures.
2. Check whether depth pays on held-out Rustduck games including real search positions, the current validation set and held-out T80. Price a zero-contribution implementation with real executed products on identical trees. Measure whole-game AVX2 and AVX-512 positions. Promote only if the gain survives integer export and the second read beats the matched fixed head across seeds. A weak 16-channel result warrants a wider quality ceiling before rejecting the family if the plant reveals a capacity limit.
3. For a leap claim, require a scaling curve. First ask whether a wider, free-of-time version beats ordinary NNUE by at least 50 Elo at 100k, with a positive lower confidence bound, and whether more reads improve on one. Then charge time and require replication at longer clocks. These are proposed investment criteria. A small flat improvement belongs in the ordinary queue. Only a continuing return to depth at low marginal cost supports the architectural case.

No engine or training jobs started.
