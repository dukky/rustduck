# Compile a deep chess evaluator into an incrementally updated tree of tables

Research backlog, 1 January. The bet is that a chess engine can afford a deep nonlinear evaluation at every node if **the intermediate layers themselves survive a move**. Train a hierarchy of small discrete functions. Enumerate each function's input domain at export. Preserve all intermediate results across make and undo. The decisive property is bounded fan-out through the entire evaluator.

## First design

Split the board into sixteen 2×2 tiles. The exact contents of a tile are a base-13 integer (empty plus twelve piece types). One shared lookup gives each tile sixteen learned four-bit codes. Merge pairs of tiles to cover 2×4, then 4×4, 4×8 and the board. Each merge reads one code from each child per output lane. The two nibbles select one of 256 entries. Different lanes can use different wiring. Each merge has its own tables so location matters. Train the wiring or start with fixed permutations. Make the final neural head see intermediate codes as well as the root, so a distant signal survives a poor merge. Charge that readout.

A move updates the changed tile keys by additions and subtractions. Recompute their ancestors once per level, stopping where the codes stay the same. Keep the tree per ply or log changed codes for undo. With two touched tiles at most nine nodes change, including the leaves. With four, at most fifteen. Each internal node costs sixteen indexed reads in the prototype. The shared leaf table has 28,561 entries of 16 bytes, and the 15 merge tables total 61,440 bytes at one byte per code. The complete tables occupy about 506 KiB. Dependent reads and cache contention could still make this expensive. The reference uses one absolute board and would give side to move and rule context separately to the head.

**What could make this a leap?** An arbitrarily expensive teacher for a local merge can be compiled into exactly the same lookup cost if its input and output alphabets stay fixed. A larger teacher helps only if it learns a better finite function. Deep composition is where the cross-board capacity comes from. The first useful application would be a parallel path alongside NNUE. The larger ambition is to replace costly evaluation work once the hierarchy can maintain quality. The [matrix proposal](dynamic-layers-2027-01-01.md) has the advantage of direct access to attack information. Its matrix products run at every evaluation. Here the engine can reuse nonlinear intermediate results across siblings and undo.

## What I checked

- In the [older search-position sample](https://github.com/dukky/rustduck/blob/23b2a07a/scripts/diag/pos/PLAN.md), 38,358 filtered positions from the first 1,000 root groups gave within-root repeats of 0.01% for entire piece placements, 1.67% for one colour, 28.24% for 4×4 tiles, 59.66% for 2×4 and 79.59% for 2×2. Empty tiles count. Only one evaluation in 1,500 was sampled before filtering. These numbers describe spatial redundancy, with no claim about a live cache hit rate or performance.
- I checked incremental updates against rebuilding all 31 nodes with synthetic random tables. Across the last move of all 2,764 nonempty histories in the second-opinion archive, both forward and undo matched, averaging 6.99 nodes recomputed per forward move, maximum 11. This measures one move at a time. A live lazy evaluator can skip multiple plies between requests. It must be charged for the resulting changes. The Python prototype scans the board to identify changed squares. The engine already has that information in make/undo.
- [Whole lines](https://github.com/dukky/rustduck/blob/0d76bd26/docs/lines-2027-01-01.md) cost 7–8% even after tuning, largely for identifying and encoding the active lines. Tiles have fixed addresses and no search for sliders. Their weakness is geometric. A bishop, its blocker and a vulnerable king may first meet near the top. The original 16-lane example also gives each output lane very little information from any one tile. A large part of the risk is representational.
- Research precedents include [hierarchically aggregated computation graphs](https://arxiv.org/abs/1906.03707), [hierarchical discrete representations](https://papers.neurips.cc/paper_files/paper/2019/file/5f8e2fa1718d1bbcadf1cd9c7a54fb8c-Paper.pdf) and [differentiable logic networks](https://arxiv.org/abs/2210.08277). Their results motivate the design. Its chess value remains unmeasured.

## First test for Claude when the queue permits

1. **Establish the information ceiling before engineering.** Give a continuous, generously wide hierarchy the same root and intermediate taps as the discrete candidate. Measure its incremental value over current NNUE on identical positions, ordinary loss and independently judged real search decisions. Compare extra ordinary lanes, a fixed random partition with the same fan-out, and an equal-size flat bag of tile embeddings. Include a second geometry that joins rank and file neighbours early. A synthetic blocker-removal task spanning tiles checks the bottleneck.
2. **Find the cost of discrete codes.** Compare 16, 32 and 64 lanes, soft training followed by hard codes, and direct end-to-end discrete training. Require hard exported tables to reproduce hard inference exactly. Keep the same data, two seeds and a current validation split. If the continuous model wins but hard codes lose, vary lane connectivity before scaling. If a flat sum matches the hierarchy, the core hypothesis fails.
3. **Measure the real bill.** Compare full rebuild, incremental and no extra path at identical search nodes on game positions. Include head, state traffic, cold cache, deferred updates, king moves, promotions, castling and en passant. Interleave builds on AVX2 and AVX-512. Test search parity between incremental and rebuilt hard tables. For a replacement arm charge the work removed.
4. **Keep the leap criterion demanding.** My proposed bar is at least +50 at 100k nodes with a positive lower bound for the generous model, and further improvement with deeper composition at a matched price. Test the exported version at equal clocks and require the usual CI gate. A small win belongs in the regular queue. The evidence so far justifies an architectural screen only.

Reproduce the diagnostics from the repository root with the local archives.

```sh
python3 scripts/diag/projected_boards.py ~/rustduck-data/pos-pilot-labels-1222.tgz
scratch=$(mktemp -d)
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > "$scratch/chesslib.py"
PYTHONPATH="$scratch" python3 scripts/diag/table_tree.py ~/rustduck-data/bet-second-opinion-1231-data.tgz
```
