# Rustduck 1.1 (DRAFT, not released)

Fill in every `{{...}}` at the freeze, re-check "What is new" against `git log v1.0..` for work merged after
22 December 2026, then remove this paragraph and "DRAFT".

**Rustduck 1.1** is a UCI chess engine written in Rust with no dependencies beyond the standard library
(https://github.com/dukky/rustduck).

| Release | Rustduck 1.1 |
|---|---|
| Strength | **{{RATING}}** (95% interval {{LOW}}-{{HIGH}}), self-tested on the CCRL Blitz scale, 1 thread; **not an official CCRL rating**. 1.0 measured 3690 (3676-3704) in a smaller test (440 games, 11 opponents, 64 MB hash) |
| Bench | `{{BENCH}}` nodes: every binary must print this for `bench` |
| Code | tag `v1.1`; apart from the version number the engine is `{{SHA}}`, the commit the ladder measured |

## Which file

| Your machine | File (`rustduck-1.1-...`) |
|---|---|
| Windows / Linux PC from 2013 on (Intel Haswell and later, every AMD Ryzen): **most testers** | `windows-x86-64-v3.exe` / `linux-x86-64-v3` |
| Older x86-64 PC without AVX2 (needs SSE4.2 and POPCNT) | `windows-x86-64-v2.exe` / `linux-x86-64-v2` |
| Mac with Apple Silicon / Intel Mac | `macos-arm64` / `macos-x86-64` |
| Linux on 64-bit ARM | `linux-aarch64` |

There is no separate AVX-512 build: every x86-64 file picks the fastest network code your CPU can run when it starts.

Check a download:
1. Compare its SHA-256 with `SHA256SUMS` (Linux `sha256sum -c SHA256SUMS --ignore-missing`, macOS
   `shasum -a 256 <file>`, Windows `certutil -hashfile <file> SHA256`).
2. Linux and macOS: `chmod +x <file>`. macOS may also need `xattr -d com.apple.quarantine <file>`, and Windows
   SmartScreen may ask you to confirm: the files are not code-signed.
3. Run `<file> bench`. The line `Nodes searched` must show the bench number above.

## What is new since 1.0

**Evaluation**
- A larger network: each side's feature weights now come in four sets, chosen by how much material the opponent
  has left. That idea comes from the public write-ups of [Triumviratus](https://github.com/Tors3/Triumviratus); the
  implementation, the material boundaries and the training are our own. The network was trained further on the same
  kind of data as before (see "Credits and licences").
- The network's last layer is stored more finely, so less is lost to rounding.

**Speed**
- Much of the work went into doing the same calculations in less time: network updates, move generation, move
  sorting and memory layout, on AVX2, AVX-512 and ARM.
- Against 1.0, plain builds of both search about 29% (AVX-512) and 26% (AVX2) more positions a second, although the
  network is larger. This corrects for 1.0 counting some positions twice (see "For testers"). Measured on one Ryzen
  9600X, the AVX2 figure with AVX-512 switched off.
- Of that, the last round of work (evening of 22 December) took 7.7% (AVX-512) and 6.0% (AVX2) off the time per
  position in profile-guided builds.
- The two `x86-64-v3` files are built with profile-guided optimisation (2-4% less time per position on the six x86
  CPU types we tried). {{Confirm for both files in the workflow's build table, or say which one is a plain build.}}
- Windows can use large memory pages if your account has the "Lock pages in memory" right. Without it nothing changes.

**Search and time use**
- Singular extensions are limited along one line of play, and correction history was retuned.
- Moves in positions that were once on the main line are reduced less.
- The engine now looks at the opponent's clock as well as its own when it decides how long to think.

**Fixes**
- `go searchmoves` is supported.
- An illegal move in a `position` command is reported and the rest of the list ignored; 1.0 skipped it and played on.
- A FEN with an impossible en passant square is accepted without that square.
- Two knights against a bare king, and bishops that all stand on one colour, are scored as draws (a mate already on
  the board is still found).
- Stalemate is recognised at the end of a search line when the side to move has only its king and pawns left; 1.0
  scored such positions as if the game went on.
- Mates that would come too late for the fifty-move rule are no longer trusted from the hash table.
- Tablebases: missing DTZ files are handled, `SyzygyProbeLimit` also applies at the root, and ties between equally
  good tablebase moves are resolved correctly after a repetition.
- An infinite search stops when the GUI closes the engine's input, and the final node count is right after `stop`.

## For testers: what changed

- **UCI options:** the same list and defaults as 1.0 (`Hash` 256 MB, `Threads` 1, `Move Overhead` 10 ms, own book off).
- **Speed figures are not comparable with 1.0.** 1.0 counted some positions twice, so 1.1 reports fewer nodes for the
  same work; `go nodes N` searches more real positions than in 1.0.
- **Size:** the files are about 78 MB (40 MB in 1.0) because of the larger network, and the engine needs about 40 MB
  more memory for it.
- **`EvalFile`:** network files are tied to the engine version. 1.1 refuses a 1.0 network with a message and keeps its own.
  Leave the option empty.
- **Command line:** commands can be given as arguments, for example `rustduck bench`.
- **Rated configuration:** `Threads=1`. 4 threads measured about +80 Elo over 1 in self-play before 1.0; more threads
  work but their strength is not measured.
- If it loses on time in a slow GUI or online, raise `Move Overhead` to 50-100.

## Known limits

- No pondering, MultiPV, Chess960 or `go mate`.
- `info` lines show the best move only, not the full line, and no `seldepth`, `nps` or `hashfull`.
- The Linux files need glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9), as in 1.0. On older systems build from source.
- Syzygy: up to 5 pieces by default. The prober was checked on 3-5-piece tables only, not on 6 and 7.

## How the strength was measured

One ladder, registered before it was played: {{GAMES}} games at 120+1 against 15 engines with published CCRL Blitz
ratings from 3487 to 3773, one thread each, 256 MB hash, 3-4-5-piece Syzygy tablebases where the engine supports them,
and the clock scaled to each machine's speed. Attempt {{K}} for 1.1; every attempt is in `tests/ladder-log.jsonl`.
The measured build is a normal build, not the profile-guided one. CCRL testers use other hardware, books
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
