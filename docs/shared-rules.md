# The search rules, written once

`src/shared/rules.rs` is the whole search: iterative deepening, windows, main search, quiescence, endgame tables and every option. rustc compiles it as it is, so the engine has no build step for it. A
compiler in engine-learning (`experiments/gpu-compiler`) makes the graphics card's program from the same file.

| File | What belongs there |
|---|---|
| `src/shared/rules.rs` | What the search decides, and the formulas for move scores, histories and the correction of the static eval |
| `src/shared/runtime.rs` | What the rules stand on: board, picker, tables, prefetches, net, clock, stop, helper threads, the recorder of the search tests |
| `src/search.rs` | UCI `go`, time limits, the tables themselves, the picker and its lists, exchange values, tests |

**To change the search,** edit the rules. The subset of Rust they use is described at the top of the file; `scripts/diag/rules_subset.py src/shared/rules.rs` checks it in some milliseconds, also in CI, and names the line. A change needs the usual gates; nothing about the card. If it needs something new from the runtime, add a method to `Searcher` in `runtime.rs`; CI does not ask for the card's half of it.

**Kept apart by the compiler:** `Ply` and `Depth` are types of their own, so are bounds, stages and kinds of draw; a move that may be missing is an `Option<Move>`. The draw floor of a position that can be repeated is applied in one
place, around `node`. A move list used before it was made stops with a message in every build.

**Scores of quiets** are the exception to "one place": the AVX-512 and AVX2 kernels in `picklist.rs` repeat `quiet_score`, and `vector_quiet_scores_match_scalar` compares them.

**Same play?** `scripts/diag/same_search.py OLD NEW --tb DIR` compares two builds: bench, 2,000 searches with game histories, some root moves only, endgames with tables in use, high fifty-move clocks. With `--options 2` and two builds with
`--features tune`, every option too.

**Do the tests still see errors?** `scripts/diag/search_faults.py` plants them in the rules one at a time.

**The card** is brought up to date from engine-learning: `sync.py` and `check_engine.sh`, see `CHANGING.md` there. Its players have no endgame tables, no clock and small tables; everything else has to be equal, move for move and node for node.
