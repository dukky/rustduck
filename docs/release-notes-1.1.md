# Rustduck 1.1: full notes

The short version is on the [release page](https://github.com/dukky/rustduck/releases/tag/v1.1).

| Release | Rustduck 1.1 |
|---|---|
| Strength | **3716** (95% interval 3710-3722), self-tested on the CCRL Blitz scale, 1 thread, 3,000 games; **not an official CCRL rating**. 1.0 measured 3690 (3676-3704) |
| Bench | `146525` |
| Code | tag `v1.1` |

## What's new since 1.0

**Strength**
- +89 Elo (+81 to +97) against 1.0 on our OpenBench server: 1,500 games at 60+0.6 with scaled clocks, 1 thread, 256 MB hash, 556 wins, 765 draws, 179 losses.

**Evaluation**
- (768x64 -> 1536)x2, against 16 input buckets in 1.0, and trained longer.
- Each side picks its weights by the opponent's non-pawn material and queen, in five bands (minor 3, rook 5, queen 9): 0-4, 5-7 and 8+ without a queen, up to 27 and 28+ with one. Material and queen bands are an idea from [Triumviratus](https://github.com/Tors3/Triumviratus); the other boundaries, the code and the training are ours.
- Within each band the weights also depend on the king's square: 16, 15, 15, 9 and 9 king buckets, horizontally mirrored.
- The first layer after the input weights has 16 neurons, down from 32. One goes straight to the output and replaces the separate linear output, a split known from Stockfish's networks. +11.9 Elo (+7.8 to +15.9), 8,002 games at 10+0.1.
- 8 output buckets by piece count, as in 1.0.

**Search and time use**
- Two joint tunes of about 20 search and time values, one for each of the two newest networks: 44,000 games on processors and 24,000 on a graphics card.
- Double singular extensions outside the main line: +6.1 Elo, 4,834 games at 60+0.6.
- A limit on how often one line can be extended by singular extensions.
- Smaller reductions for moves in positions that were once on the main line.
- Reductions are summed in 1/1024 plies, so small terms now count.
- Correction history retuned.
- Time management uses the opponent's clock: +5.5 Elo (+1.5 to +9.5).
- Two groups of settings from 1.0 did not hold up in longer tests and were taken back.

**Speed**

| CPU | Positions per second against 1.0 |
|---|---|
| AMD Zen 5 (Ryzen 9600X), AVX-512 | +61% (58% to 64%) |
| AMD Zen 5 (Ryzen 9600X), AVX2 | +48% (47% to 50%) |
| Intel Broadwell, AVX2 | +58% (57% to 60%) |

- Network: fewer memory reads and writes per update, cheaper refreshes, faster first layer, and the smaller layer above.
- Move picking: quiet moves are scored and selected in blocks.
- Memory: earlier prefetches, smaller attack tables, 2 MB pages for the network and its working memory.
- Apple Silicon: NEON kernels and prefetches, 16% less time per position on an M3.
- The `avx2` files are profile-guided builds.
- Windows uses large pages if the account has been given the "Lock pages in memory" right (from an administrator account, also start it with "Run as administrator"); an `info string` says whether it got them.

## Fixes

- A sudden mate or tablebase score no longer makes the engine repeat one search depth hundreds of times. On 700 positions with 4 to 8 pieces and tablebases it needs a third of the positions searched to reach the same depth.
- Once the tablebases have decided the position, the engine moves within 1 to 2 seconds and always makes progress towards the win.
- `go searchmoves` is supported.
- `go movetime` keeps the `Move Overhead` reserve.
- An illegal move in a `position` command is reported and the rest of the list ignored.
- A FEN with an impossible en passant square is accepted without that square, and some repetitions after a double pawn move are no longer missed.
- Two knights against a bare king, and bishops that all stand on one colour, are scored as draws.
- Stalemate is recognised at the end of a search line when the side to move has only its king and pawns left.
- Mates that would come too late for the fifty-move rule are no longer trusted from the hash table.
- Tablebases: missing DTZ files are handled, `SyzygyProbeLimit` also applies to the position on the board, ties between equally good moves are resolved correctly after a repetition, and tablebase results no longer distort the evaluation of other positions.
- An infinite search stops when the GUI closes the engine's input, and the final node count is right after `stop`.

## For testers

- Same UCI options and defaults as 1.0 (`Hash` 256 MB, `Threads` 1, `Move Overhead` 10 ms, own book off).
- Node counts are not comparable with 1.0, which counted some positions twice.
- Networks made for 1.0 do not load in 1.1.
- The files are about 77 MB (40 MB in 1.0), and the engine uses about 40 MB more memory.
- Commands can be given as arguments, for example `rustduck bench`.
- If it loses on time in a slow GUI or online, raise `Move Overhead` to 50-100.
- Threads: in self-play, 8 threads scored +168 Elo over 1 thread.

## Known limitations

- No pondering, MultiPV, Chess960 or `go mate`.
- `info` lines show the best move only, not the full line, and no `seldepth` or `hashfull`; `nps` comes once, at the end of the search.
- With one piece more than your tablebases cover, a single move can take very long.
- A stored tablebase score can be reused too late in the fifty-move count. Fixed in the next version.
- `isready` sent at the same moment as `go infinite` may be answered only after `stop`. Fixed in the next version.
- Syzygy: up to 5 pieces by default; not checked with 6 and 7.
- The Linux files need glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9).

## How the rating was measured

3,000 games at 120+1 against 15 engines with published CCRL Blitz ratings from 3487 to 3773: 1 thread, 256 MB hash, 3-4-5-piece Syzygy tablebases where supported, the clock scaled to each machine's speed. Result: 3716.0 (3710.1 to 3722.0), no losses on time.

- Games: [main run](https://github.com/dukky/rustduck/actions/runs/52029845174). Three of its 30 parts failed on a download before their first game and were played separately ([1](https://github.com/dukky/rustduck/actions/runs/52035599200), [2](https://github.com/dukky/rustduck/actions/runs/52044941090), [3](https://github.com/dukky/rustduck/actions/runs/52045772580)); all 3,000 games are in the result.
- Release rule, fixed on 21 December: the lower end of the interval must be at least 3700. Four earlier builds were rated under it: [3709](https://github.com/dukky/rustduck/actions/runs/51573042658), [3710](https://github.com/dukky/rustduck/actions/runs/51647085544), [3715](https://github.com/dukky/rustduck/actions/runs/51900858690) and [3715](https://github.com/dukky/rustduck/actions/runs/51975515470).
- 1.0 was measured in 440 games against 11 engines with 64 MB hash.

## Credits and licences

- Rustduck: Apache License 2.0. As far as our reviews have found, it contains no code copied from other engines; see [`CREDITS.md`](../CREDITS.md) and [`provenance-review.md`](provenance-review.md).
- **Training data notice:** the embedded network is a Produced Work, trained on Rustduck's own self-play games and in part on the Leela Chess Zero training data (test80 run, 2024), which is (c) its contributors and made available under the [Open Database License 1.0](http://opendatacommons.org/licenses/odbl/1.0/); rights in its individual contents are under the [Database Contents License 1.0](http://opendatacommons.org/licenses/dbcl/1.0/).
- AI disclosure: Most of Rustduck's code is written by AI coding agents, which are also used in testing. The maintainer, dukky, sets the direction of the work, what to implement and ideas to try, and has the final say on what ships.
- Thanks to the authors of fastchess, of the test opponents and of the opening books, and to the CCRL testers.
