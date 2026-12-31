# Tools of bet 5 (masks over destinations)

Rules and results: `docs/bet-destinations-2026-12-31.md`. Rust and numpy; nothing here enters the engine. Build with `RUSTFLAGS="-C target-cpu=native" cargo build --release`.

| file | does |
|---|---|
| `src/board.rs` | `literals(pos, side)`: 37 masks for a side X, board turned so that X moves up (names in `NAMES`), 9 more by kind of man, 6 disjoint regions; `step`; `scatter` (the broken-alignment control); FEN; `tactical` |
| `src/fit.rs` | combinations written as `XN !YP E K[ XP !Yall ]` (AND of literals, `!` not, `U D S K N[ .. ]` a mask moved up, down, sideways, by a king's or knight's step); greedy choice (`choose`), ridge readout, layer of 32, small piece-square nets |
| `src/main.rs` | `sample OUT LC0.bin EXCLUDE.fen... < own.txt` makes `OUT.pos` (112 bytes a row: 12 boards, score, result, source, part 0 fit / 1 tune / 2 test, side, game) and `OUT.fen`; `run DIR NET ARM...` fits arms; `show FEN` prints the masks; `tact`, `mat` |
| `an.py` | gains beyond the base with 95% intervals |
| `shadow.py COMBOS ENGINE_DIR` | compiles a file of combinations into a copy of the engine, run at each evaluation, result thrown away; `DEST=1` or `0` at build time turns it on or off |

`run DIR NET ...` reads `DIR/s.pos`, `DIR/s.NET` (a value a line for each position, engine units, side to move), `DIR/J.tsv` and `N.tsv` (truth, tab, FEN) with `J.NET`, `N.NET`; writes `DIR/ARM.combos` and `ARM.J/N/T` (what to add to the value: ridge, small layer). Arms: `base mob fixed rand:SEED learn deep broken brokenread:1 rel prefix:N pst:H`. Environment: `T` threads, `SIZE` combinations, `PLANT=0.05`, `OUT` prefix, `MIX=1`.
Values come from `evalf` of `rankpatch.py` on branch `net-gain-1229`. Fitting data: own self-play text and Lc0 records of January 2024; never the validation sets, and the judged positions are taken out by `sample`.
