# Rustduck 1.1

**Rustduck 1.1** is a UCI chess engine written in Rust with no dependencies beyond the standard library
(https://github.com/dukky/rustduck).

| Release | Rustduck 1.1 |
|---|---|
| Strength | **3716** (95% interval 3710-3722), self-tested on the CCRL Blitz scale, 1 thread, 3,000 games; **not an official CCRL rating**. 1.0 measured 3690 (3676-3704) in a smaller test (440 games, 11 opponents, 64 MB hash) |
| Bench | `146525` nodes: every binary must print this for `bench` |
| Code | tag `v1.1`; apart from the version number the engine is the rated build `ddd1b1a1` |

## Which file

| Your machine | File (`rustduck-1.1-...`) |
|---|---|
| Windows / Linux PC from 2013 on (Intel Haswell and later, every AMD Ryzen): **most testers** | `windows-avx2.exe` / `linux-avx2` |
| Only for x86-64 PCs without AVX2 (needs SSE4.2 and POPCNT) | `windows-compat.exe` / `linux-compat` |
| Mac with Apple Silicon / Intel Mac | `macos-arm64` / `macos-x86-64` |
| Linux on 64-bit ARM | `linux-aarch64` |

There is no separate AVX-512 file: the `avx2` file uses AVX-512 by itself if your CPU has it. In 1.0 these files were
called `x86-64-v3` (now `avx2`) and `x86-64-v2` (now `compat`).

Check a download:
1. Compare its SHA-256 with `SHA256SUMS` (Linux `sha256sum -c SHA256SUMS --ignore-missing`, macOS
   `shasum -a 256 <file>`, Windows `certutil -hashfile <file> SHA256`).
2. Linux and macOS: `chmod +x <file>`. macOS may also need `xattr -d com.apple.quarantine <file>`, and Windows
   SmartScreen may ask you to confirm: the files are not code-signed.
3. Run `<file> bench`. The line `Nodes searched` must show the bench number above.

## What is new since 1.0

**Strength**
- On our rating scale (self-tested, CCRL Blitz scale, not an official CCRL rating) 1.1 measures 3716; 1.0 measured 3690.
- In a direct match at 60+0.6 (1 thread, 256 MB hash, 1,036 games, 26 December), 1.1 scored +86 Elo against 1.0 (95%
  interval +75 to +96): 370 wins, 546 draws, 120 losses, with no crash, time loss or illegal move. Matches between two
  versions of one engine exaggerate: against other engines expect much less, as the rating shows.
- **What was measured on which build.** The rating was measured on `ddd1b1a1`, the released engine. The match against
  1.0 was played by `4cb09edb`, before the last two fixes: the clock once the tablebases have decided the position, and the
  search window after a mate or tablebase score. The search-window fix was checked against the build without it, with
  tablebases on: +1.6 Elo (-3.4 to +6.6) in 4,096 games at 10+0.1, so no loss of strength.

**Evaluation**
- A larger network, trained longer: each side now has five sets of input weights and uses the one that fits what the
  opponent has left (how much material, and whether there is a queen). Choosing weights by material, and splitting by
  the queen, are ideas from the public write-ups of [Triumviratus](https://github.com/Tors3/Triumviratus); the
  implementation, the other boundaries and the training are our own. The kind of training data is unchanged (see
  "Credits and licences").
- Smaller final layers: the first small layer has 16 neurons instead of 32, and one of them goes straight to the output
  in place of a separate linear output, a split known from Stockfish's networks. The code and the training are ours.
  This network scored +11.9 Elo (+7.8 to +15.9, 8,002 games at 10+0.1) against the one before it.

**Search and time use**
- The search and time settings were tuned together twice, about 20 values each time: once for each of the two newest
  networks, in 44,000 games on processors and 24,000 on a graphics card.
- When one move is clearly better than every alternative, the engine now looks two plies deeper at it, not one, outside the
  main line (+6.1 Elo in 4,834 games at 60+0.6).
- The engine limits how often one line of play can be searched deeper than planned, and shortens the search less for
  moves in positions that were once on the main line.
- Small adjustments to how deeply late moves are searched now take effect; before, rounding hid some of them.
- When estimating an exchange of pieces, the engine now gets the size of the gain or loss right, not only its sign.
- It looks at the opponent's clock as well as its own, and plans a little more time per move than 1.0.
- Two groups of settings that shipped in 1.0 did not hold up in longer tests and were taken back.

**Speed**
- The same calculations take less time, on Intel, AMD and ARM processors.
- Positions searched per second, counted the same way for both versions and with the released kinds of file: 61% more than
  1.0 (58% to 64%) on a Ryzen 9600X with AVX-512, 48% more (47% to 50%) on the same PC with AVX2 only, and 58% more (57% to
  60%) on an Intel Broadwell server with AVX2. The PC was busy with other work; both versions took turns on one core.
- Part of this depends on the maker of the processor: on Intel the engine writes less to memory, which did not help on AMD.
- The two `avx2` files are built with profile-guided optimisation: the compiler uses a trial run to arrange the
  code.
- Windows can use large memory pages, which speeds up memory access, if your account has the "Lock pages in memory"
  right. The engine says in an `info string` whether it got them. Without the right it works as before.

**Fixes**
- A sudden mate or tablebase score could make the engine repeat one search depth hundreds of times, because it widened its
  score window in small steps; 1.0 has the same rule. Now it opens the window at once. On 700 positions with 4 to 8 pieces and
  tablebases it needs about a third of the positions searched to reach the same depth (125 million against 365 million).
- `go searchmoves` is supported.
- `go movetime` keeps the `Move Overhead` reserve; 1.0 used the full time.
- An illegal move in a `position` command is reported and the rest of the list ignored; 1.0 skipped it and played on.
- A FEN with an impossible en passant square is accepted without that square, and some repetitions after a double pawn
  move are no longer missed.
- Two knights against a bare king, and bishops that all stand on one colour, are scored as draws (a mate already on
  the board is still found).
- Stalemate is recognised at the end of a search line when the side to move has only its king and pawns left; 1.0
  scored such positions as if the game went on.
- Mates that would come too late for the fifty-move rule are no longer trusted from the hash table.
- Tablebases: missing DTZ files are handled, `SyzygyProbeLimit` also applies to the position on the board, ties between
  equally good tablebase moves are resolved correctly after a repetition, and tablebase results no longer distort the
  evaluation of other positions.
- Once the tablebases have decided the position on the board, the engine moves within 1 to 2 seconds and always makes
  progress towards the win. Before this fix it could think for minutes there: 145 seconds were seen once with 12 minutes +
  8 seconds on the clock. The clock rule had the same gap in 1.0.
- An infinite search stops when the GUI closes the engine's input, and the final node count is right after `stop`.

## For testers: what changed

- **UCI options:** the same list and defaults as 1.0 (`Hash` 256 MB, `Threads` 1, `Move Overhead` 10 ms, own book off).
- **Speed figures are not comparable with 1.0.** 1.0 counted some positions twice, so 1.1 reports fewer nodes for the
  same work; `go nodes N` searches more real positions than in 1.0.
- **Hash:** the default stays 256 MB. Our rating games now use 256 MB too; 1.0 was measured with 64 MB.
- **Size:** the files are about 77 MB (40 MB in 1.0) because of the larger network, and the engine needs about 40 MB
  more memory for it.
- **`EvalFile`:** network files are tied to the engine version. 1.1 refuses a 1.0 network with a message and keeps its own.
  Leave the option empty.
- **Command line:** commands can be given as arguments, for example `rustduck bench`.
- **Rated configuration:** `Threads=1`. In self-play, 4 threads measured about +80 Elo over 1 before 1.0, and 8 threads
  +168 over 1 in December 2026. Our strength figures are for one thread.
- If it loses on time in a slow GUI or online, raise `Move Overhead` to 50-100.

## Known limits

- No pondering, MultiPV, Chess960 or `go mate`.
- `info` lines show the best move only, not the full line, and no `seldepth` or `hashfull`; `nps` comes once, at the end
  of the search. The 1.0 notes announced fuller output; it is not done yet.
- The Linux files need glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9), as in 1.0. On older systems build from source.
- With one piece more than your tablebases cover, a single move can still take very long: 173 seconds were seen once with 12
  minutes + 8 seconds on the clock.
- Two small faults, both also in 1.0, were found too late to change the rated build. A tablebase win or loss kept in the hash
  table can be used again when the fifty-move rule has made it a draw; we saw it in constructed positions, and in 5,196
  test endings it changed no result. And if a GUI sends `isready` in the same moment as `go infinite`, `readyok` may come
  only after `stop`; we know of no GUI that does this. Both are to be fixed in the next version.
- Syzygy: up to 5 pieces by default. The prober was checked on 3-5-piece tables only, not on 6 and 7.

## How the strength was measured

The rule was fixed on 21 December: release when the lower end of a build's 95% interval is 3700 or more. The released engine,
`ddd1b1a1`, played 3,000 games at 120+1 against 15 engines with published CCRL Blitz ratings from 3487 to 3773, one thread
each, 256 MB hash, 3-4-5-piece Syzygy tablebases where the engine supports them, and the clock scaled to each machine's
speed: 3716.0 (3710.1 to 3722.0), no losses on time
([run](https://github.com/dukky/rustduck/actions/runs/52029845174)). Three of its 30 parts stopped before their first game because a
download failed; their 300 games were played in runs of their own and are included
([1](https://github.com/dukky/rustduck/actions/runs/52035599200),
[2](https://github.com/dukky/rustduck/actions/runs/52044941090),
[3](https://github.com/dukky/rustduck/actions/runs/52045772580)). It was the fifth build rated under this rule; the four
before it also met it ([3709](https://github.com/dukky/rustduck/actions/runs/51573042658),
[3710](https://github.com/dukky/rustduck/actions/runs/51647085544),
[3715](https://github.com/dukky/rustduck/actions/runs/51900858690) and
[3715](https://github.com/dukky/rustduck/actions/runs/51975515470), 3,000 games each).
The rated build was a normal build, not the profile-guided one; for the same source, those two play the same moves for the same number of positions. CCRL testers use other hardware, books
and opponents, so an official rating may differ, quite possibly downward.

## Credits and licences

- Rustduck: Apache License 2.0. As far as our reviews have found, it contains no code copied from other engines; see `CREDITS.md` and `docs/provenance-review.md`.
- **Training data notice:** the embedded network is a Produced Work, trained on Rustduck's own self-play games and in
  part on the Leela Chess Zero training data (test80 run, 2024), which is (c) its contributors and made available under
  the [Open Database License 1.0](http://opendatacommons.org/licenses/odbl/1.0/); rights in its individual contents
  are under the [Database Contents License 1.0](http://opendatacommons.org/licenses/dbcl/1.0/).
- AI disclosure: the code is written by AI coding agents, nearly all of it by Anthropic's Claude in Claude Code. The
  maintainer, dukky, directs the work and decides what ships. See the README.
- Thanks to the authors of fastchess, of the test opponents and of the opening books, and to the CCRL testers.
