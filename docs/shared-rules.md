# The search rules, written once

`src/shared/rules.rs` is the whole search: iterative deepening, windows, main search, quiescence, endgame tables and every option. rustc compiles it as it is, so the engine has no build step for it. A
compiler in engine-learning (`experiments/gpu-compiler`) makes the graphics card's program from the same file.

| File | What belongs there |
|---|---|
| `src/shared/rules.rs` | What the search decides, and the formulas for move scores, histories and the correction of the static eval |
| `src/shared/runtime.rs` | What the rules stand on: board, picker, tables, prefetches, net, clock, stop, helper threads, the recorder of the search tests |
| `src/search.rs` | UCI `go`, time limits, the tables themselves, the picker and its lists, exchange values, tests |

**To change the search,** edit the rules. The subset of Rust they use is described at the top of the file. A change needs the usual gates; nothing about the card. If it needs something new from the runtime, add a method to `Search` in `runtime.rs`.

**Same play?** `scripts/diag/same_search.py OLD NEW --tb DIR` compares two builds: bench, 2,000 searches with game histories, some root moves only, endgames with tables in use, high fifty-move clocks. With `--options 2` and two builds with
`--features tune`, every option too.

**Do the tests still see errors?** `scripts/diag/search_faults.py` plants them in the rules one at a time.

**The card** is brought up to date from engine-learning: `sync.py` and `check_engine.sh`, see `CHANGING.md` there. Its players have no endgame tables, no clock and small tables; everything else has to be equal, move for move and node for node.
