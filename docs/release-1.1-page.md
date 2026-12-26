**Rustduck 1.1** is a UCI chess engine written in Rust with no dependencies beyond the standard library.

| Release | Rustduck 1.1 |
|---|---|
| Strength | **3715** (95% interval 3709-3721), self-tested on the CCRL Blitz scale, 1 thread, 3,000 games, measured just before the last search fix; **not an official CCRL rating**. 1.0 measured 3690 (3676-3704) |
| Bench | `146525` nodes: every binary must print this for `bench` |
| Code | tag `v1.1`; apart from the version number the engine is `ddd1b1a1`: the rated engine `6bd92fd1` plus one search fix |

## Which file

| Your machine | File (`rustduck-1.1-...`) |
|---|---|
| Windows / Linux PC from 2013 on (Intel Haswell and later, every AMD Ryzen): **most testers** | `windows-avx2.exe` / `linux-avx2` |
| Only for x86-64 PCs without AVX2 | `windows-compat.exe` / `linux-compat` |
| Mac with Apple Silicon / Intel Mac | `macos-arm64` / `macos-x86-64` |
| Linux on 64-bit ARM | `linux-aarch64` |

The `avx2` file uses AVX-512 by itself if your CPU has it. In 1.0 these files were called `x86-64-v3` (now `avx2`) and
`x86-64-v2` (now `compat`). The files are not code-signed; check them against
`SHA256SUMS`.

## New since 1.0

- **Stronger:** +86 Elo (+75 to +96) against 1.0 in 1,036 games at 60+0.6. Matches between two versions of one engine
  exaggerate; against other engines expect much less, as the rating above shows. The match was
  played before the last two fixes (tablebase clock and search window), the rating before the last one. The released build
  itself has not been rated.
  <!-- CHECK GAMES: released build against 6bd92fd1, result here -->
  <!-- LATER RATING: rating of the released build here -->
- **Larger network**, trained longer. It uses different input weights depending on what the opponent has left, an idea
  from the public write-ups of [Triumviratus](https://github.com/Tors3/Triumviratus), in our own implementation.
- **Search:** settings tuned twice for the new networks, a deeper look at a move that is clearly the best, a limit on how
  often one line is searched deeper than planned, and time use that also looks at the opponent's clock.
- **Faster** on Intel, AMD and ARM: about 50-60% more positions per second than 1.0 on the two x86 machines we timed. The `avx2` files are built with profile-guided optimisation.
- **Windows large pages** if your account has the "Lock pages in memory" right.
- **Fixes:** `go searchmoves` works, `go movetime` keeps the `Move Overhead` reserve, illegal moves in `position` are
  reported, and several rare draw, stalemate, fifty-move and tablebase cases are scored correctly. Once
  the tablebases have decided the position on the board, it moves within 1 to 2 seconds and always makes progress towards
  the win. A sudden mate or tablebase score no longer makes it repeat a search depth hundreds of times, as 1.0 could.

## For testers

- Same UCI options and defaults as 1.0 (`Hash` 256 MB, `Threads` 1). Ratings are measured with one thread.
- Node counts and nodes per second cannot be compared with 1.0, which counted some positions twice.
- Files are about 77 MB (40 MB in 1.0). Networks made for 1.0 do not load in 1.1.
- Not supported: pondering, MultiPV, Chess960, `go mate`. Search output shows the best move only, not the full line.
- Known limit: with one piece more than your tablebases cover, a single move can still take very long.

Full notes: [`docs/release-notes-1.1.md`](https://github.com/dukky/rustduck/blob/v1.1/docs/release-notes-1.1.md).

## Credits and licences

- Apache License 2.0. As far as our reviews have found, no code was copied from other engines; see
  [`CREDITS.md`](https://github.com/dukky/rustduck/blob/v1.1/CREDITS.md) and
  [`docs/provenance-review.md`](https://github.com/dukky/rustduck/blob/v1.1/docs/provenance-review.md).
- **Training data notice:** the embedded network is a Produced Work, trained on Rustduck's own games and in part on the
  Leela Chess Zero training data (test80 run, 2024), which is (c) its contributors and made available under the
  [Open Database License 1.0](http://opendatacommons.org/licenses/odbl/1.0/); rights in its individual contents are
  under the [Database Contents License 1.0](http://opendatacommons.org/licenses/dbcl/1.0/).
- AI disclosure: the code is written by AI coding agents, nearly all of it by Anthropic's Claude in Claude Code. The
  maintainer, dukky, directs the work and decides what ships.
- Thanks to the authors of fastchess, of the test opponents and of the opening books, and to the CCRL testers.

## Build check (release workflow)

