# Rustduck 1.1 (DRAFT, not released)

Written for the build `e5678c94` (24 December 2026). Fill in every `[...]` in capitals and every `{{...}}`, then remove
this paragraph and "DRAFT". For another build, see "If another build is released" in `ccrl-submission.md`.

**Rustduck 1.1** is a UCI chess engine written in Rust with no dependencies beyond the standard library
(https://github.com/dukky/rustduck).

| Release | Rustduck 1.1 |
|---|---|
| Strength | **[RATING]** (95% interval [LOW]-[HIGH]), self-tested on the CCRL Blitz scale, 1 thread; **not an official CCRL rating**. 1.0 measured 3690 (3676-3704) in a smaller test (440 games, 11 opponents, 64 MB hash) |
| Bench | `131490` nodes: every binary must print this for `bench` |
| Code | tag `v1.1`; apart from the version number the engine is `e5678c94`, the commit the ladder measured |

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
- On our rating scale 1.1 measures [RATING]; 1.0 measured 3690.
- In a direct match at 60+0.6 (1,532 games, finished 23 December), our version of 22 December scored +55 Elo against
  1.0 (95% interval +47 to +64). That was before the new network and the tuning below. Matches between two versions of
  one engine exaggerate: against other engines expect much less, as the rating shows.

**Evaluation**
- A larger network, trained longer: each side now has five sets of input weights and uses the one that fits what the
  opponent has left (how much material, and whether there is a queen). Choosing weights by material, and splitting by
  the queen, are ideas from the public write-ups of [Triumviratus](https://github.com/Tors3/Triumviratus); the
  implementation, the other boundaries and the training are our own. The kind of training data is unchanged (see
  "Credits and licences").
- The network's last layer is stored more finely, so less is lost to rounding.

**Search and time use**
- 18 search and time settings were tuned together in about 20,000 games with the new network.
- The engine limits how often one line of play can be searched deeper than planned, and shortens the search less for
  moves in positions that were once on the main line.
- Small adjustments to how deeply late moves are searched now take effect; before, rounding hid some of them.
- When estimating an exchange of pieces, the engine now gets the size of the gain or loss right, not only its sign.
- It looks at the opponent's clock as well as its own, and plans a little more time per move than 1.0.
- Two groups of settings that shipped in 1.0 did not hold up in longer tests and were taken back.

**Speed**
- The same calculations take less time, on Intel, AMD and ARM processors.
- The last round of this work, on 23 and 24 December, cut the time per position by 9.5% (AVX2) and 10.1% (AVX-512) on
  a Ryzen 9600X and by 11.7% on a busy Intel server (AVX2). The new network then costs about 1%. We have no
  sound figure for the whole gain since 1.0, nor for ARM processors.
- The two `avx2` files are built with profile-guided optimisation: the compiler uses a trial run to arrange the
  code. {{Confirm for both files in the workflow's build table, or say which one is a plain build.}}
- Windows can use large memory pages, which speeds up memory access, if your account has the "Lock pages in memory"
  right. The engine says in an `info string` whether it got them. Without the right it works as before.

**Fixes**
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
- An infinite search stops when the GUI closes the engine's input, and the final node count is right after `stop`.

## For testers: what changed

- **UCI options:** the same list and defaults as 1.0 (`Hash` 256 MB, `Threads` 1, `Move Overhead` 10 ms, own book off).
- **Speed figures are not comparable with 1.0.** 1.0 counted some positions twice, so 1.1 reports fewer nodes for the
  same work; `go nodes N` searches more real positions than in 1.0.
- **Hash:** the default stays 256 MB. Our rating games now use 256 MB too; 1.0 was measured with 64 MB.
- **Size:** the files are about 79 MB (40 MB in 1.0) because of the larger network, and the engine needs about 40 MB
  more memory for it.
- **`EvalFile`:** network files are tied to the engine version. 1.1 refuses a 1.0 network with a message and keeps its own.
  Leave the option empty.
- **Command line:** commands can be given as arguments, for example `rustduck bench`.
- **Rated configuration:** `Threads=1`. 4 threads measured about +80 Elo over 1 in self-play before 1.0; more threads
  work but their strength is not measured.
- If it loses on time in a slow GUI or online, raise `Move Overhead` to 50-100.

## Known limits

- No pondering, MultiPV, Chess960 or `go mate`.
- `info` lines show the best move only, not the full line, and no `seldepth` or `hashfull`; `nps` comes once, at the end
  of the search. The 1.0 notes announced fuller output; it is not done yet.
- The Linux files need glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9), as in 1.0. On older systems build from source.
- Syzygy: up to 5 pieces by default. The prober was checked on 3-5-piece tables only, not on 6 and 7.

## How the strength was measured

One ladder, registered before it was played: [GAMES] games at 120+1 against 15 engines with published CCRL Blitz
ratings from 3487 to 3773, one thread each, 256 MB hash, 3-4-5-piece Syzygy tablebases where the engine supports them,
and the clock scaled to each machine's speed. Attempt [ATTEMPT] for 1.1; every attempt is in `tests/ladder-log.jsonl`.
The measured build is a normal build, not the profile-guided one, and the 18 tuned settings had no separate long match
before it: {{update if that match has been played}}. CCRL testers use other hardware, books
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
