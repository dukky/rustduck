# Rustduck

Rustduck is a UCI chess engine written in Rust with no dependencies beyond the Rust standard library. It
uses an NNUE evaluation (a neural network embedded in the binary) and an alpha-beta search. It was called
rustfish during development and was renamed in December 2026 because another engine already used that name.

| | Details |
|---|---|
| Strength | **3716** for Rustduck 1.1 (self-tested, CCRL Blitz scale; not an official CCRL rating), 95% interval 3710–3722, 27 December 2026 (15 anchors, 3,000 games, measured on the released engine, `ddd1b1a1`). **The development version of 29 December, with a new net that sees attacks, measures 3732** [3720, 3744] (same scale, 600 games, not released). Rustduck 1.0 measured **3690** [3676, 3704] on 12 December. |
| Live progress | [rustduck-dash.dev.duk.im](https://rustduck-dash.dev.duk.im): strength over time, the test in flight, recent results, the roadmap |
| Releases | [GitHub releases](https://github.com/dukky/rustduck/releases): binaries and release notes |
| Roadmap | [`plan.md`](plan.md) |
| Licence | Apache License 2.0 ([`LICENSE`](LICENSE)); credits and data licences in [`CREDITS.md`](CREDITS.md) |
| Provenance | [`docs/provenance-review.md`](docs/provenance-review.md): what was checked for independence, what changed, what is open |

## Strength and how it is measured

The strength figure is **our own measurement, not an official CCRL rating**: Rustduck has not been tested or
listed by CCRL. We play matches against engines that have published
[CCRL Blitz](https://computerchess.org.uk/ccrl/404/) ratings and fit one rating on that scale:

- At least 600 games at 120+1 against 15 such engines, rated 3487 to 3773, one CPU each, 256 MB hash (64 MB
  before 21 December 2026, including the 1.0 figure), 3-4-5-piece
  Syzygy tablebases, openings from a standard public book, on GitHub Actions runners.
- The time control is scaled by each runner's measured speed relative to CCRL's reference machine (measured
  under full load), so games get roughly the thinking time CCRL games would.
- The 95% interval combines the game statistics with the anchors' own rating uncertainty.

CCRL testers use different hardware, books, GUIs and opponents, so an official rating could differ, possibly
downward. The workflow is [`.github/workflows/ccrl-ladder.yml`](.github/workflows/ccrl-ladder.yml) with
anchors in [`scripts/anchors-elite.json`](scripts/anchors-elite.json); every ladder is logged in
[`tests/ladder-log.jsonl`](tests/ladder-log.jsonl). Only ladders on the current anchor set (since 21 November
2026) are comparable with each other.

Goals are stated against the CCRL Blitz single-CPU list, compared with this self-tested number: 3700
is reached, next is the top 10 (tenth place was 3759 on the list of 25 December 2026).

## Download and run

Binaries are on the [releases page](https://github.com/dukky/rustduck/releases), named
`rustduck-<version>-<os>-<tier>`. The engine speaks UCI: add it to a GUI (Cute Chess, Arena, Banksia,
En Croissant, ...) as a UCI engine. It has no window of its own.

| Your machine | File |
|---|---|
| Windows / Linux PC with AVX2 (Intel 2013+ Core, AMD Ryzen; most PCs) | `windows-avx2.exe` / `linux-avx2` |
| Older x86-64 PC without AVX2 (only if `avx2` will not start) | `windows-compat.exe` / `linux-compat` |
| Mac with Apple Silicon (M1 and later) | `macos-arm64` |
| Intel Mac | `macos-x86-64` |
| Linux on ARM64, 64-bit OS (Raspberry Pi 4/5, Graviton, Ampere) | `linux-aarch64` |

There is no separate AVX-512 build: the `avx2` file detects AVX-512 and VNNI (including the 256-bit
AVX-VNNI of Intel 12th gen and later) at startup and uses them when the CPU has them, for example Intel
Ice/Tiger/Rocket Lake and Xeon Scalable, AMD Zen 4/5.
`bench` prints the kernel in use (`NNUE SIMD`).

How to tell what your CPU has:
- **Windows:** find the model in Settings > System > About (or PowerShell
  `(Get-CimInstance Win32_Processor).Name`). Core i3/i5/i7/i9 4th generation (Haswell) or newer and
  every AMD Ryzen have AVX2; some Pentium/Celeron/Atom chips do not. For certainty, Sysinternals
  `coreinfo -f` lists `AVX2` and `AVX-512` with a `*` when present.
- **Linux:** `grep -o -w -E 'avx2|avx512bw|avx512_vnni' /proc/cpuinfo | sort -u`.
- **macOS:** `uname -m` prints `arm64` (Apple Silicon) or `x86_64` (Intel).

First start: on Linux and macOS `chmod +x` the file. The binaries are not code-signed, so macOS may
refuse to open a download until you run `xattr -d com.apple.quarantine <file>`, and Windows SmartScreen
may ask you to confirm ("More info", "Run anyway").

### UCI options

| Option | Default | Notes |
|---|---|---|
| `Hash` | 256 | transposition table in MB (1-2048) |
| `Threads` | 1 | search threads (Lazy SMP); rating lists usually test with 1 |
| `MultiPV` | 1 | number of ranked continuations to report (1–256, capped by the number of eligible moves); higher values spend more search time on alternatives |
| `Clear Hash` | | empties the transposition table |
| `SyzygyPath` | empty | Syzygy tablebase folder(s), separated by `;` on Windows and `:` elsewhere |
| `SyzygyProbeLimit` | 5 | largest piece count probed |
| `Move Overhead` | 10 | ms kept back per move; raise to 50-100 if it loses on time (slow GUI, online play) |
| `EvalFile` | empty | load another net; empty means the net built into the binary |
| `OwnBook`, `BookStyle`, `BookFile` | off | small built-in opening book; leave off and use the GUI's book |

`UseNNUE` (switch to the old hand-written evaluation) and `FtStore` (internal weight storage format) exist
for testing; leave them at their defaults. Search tuning parameters are not listed in release builds.
Pondering is not supported. To check a download, type `bench` in a console: the node count must match the
release notes.

Ordinary analysis reports the searched continuation for the best move. With
`MultiPV` above 1, each completed depth reports the ranked continuations together.
`go mate N` searches for a forced mate in at most N moves for the side to move.
It uses a separate, single-threaded search and reports a mate score and line
when it finds one. It reports when there is no forced mate within the bound
or a search limit interrupts the proof. Deeper mate searches can take a long
time. Use `stop`, or add a budget such as `go mate 5 nodes 1000000`.

On Linux, the engine asks for transparent huge pages for its big tables, which is worth several percent
of speed. It only gets them if `/sys/kernel/mm/transparent_hugepage/enabled` shows `[madvise]` (the
usual default) or `[always]`.

### For testers

- **Rated configuration:** every strength figure we publish was measured with `Threads=1`.
- **Threads:** Lazy SMP, up to 32 threads. In our self-play tests 4 threads measured about +80 Elo over 1
  thread (short time control); 8 threads +168 over 1 (25 December 2026); more than 8 work but have not been measured.
- **Hash:** 1-2048 MB (default 256). Each search
  thread also uses a 32 MB evaluation cache, and the embedded net takes about 76 MB (40 MB in 1.0).
- **Which binary:** `avx2` for x86-64 CPUs from 2013 on (Intel Haswell and later, every AMD Ryzen),
  `compat` only for CPUs without AVX2. SIMD kernels (AVX2, AVX-512, VNNI) are chosen at run time in every build, so
  there is no separate AVX-512 binary; `bench` prints the one in use (`NNUE SIMD`).
- **Large pages:** on Linux the engine asks for transparent huge pages. On Windows, 1.1 and later use large
  pages if your account has been given the "Lock pages in memory" right; from an administrator account it must
  also be started with "Run as administrator". Without them it works as usual.
- **Tablebases:** Syzygy probing up to 5 pieces by default (`SyzygyProbeLimit` 5) once `SyzygyPath` is set;
  raise the limit for 6- and 7-piece tables (the prober was validated on 3-5-piece tables only).
- **Check a download:** type `bench` in a console; the node count must match the release notes.

### Build from source

Needs only a Rust toolchain (no other dependencies):

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release   # tuned for this CPU
./target/release/rustduck                                # UCI engine
printf 'bench\nquit\n' | ./target/release/rustduck
```

`target-cpu=native` matters on x86-64: without it the default target lacks POPCNT and AVX2. On Apple
Silicon a plain `cargo build --release` is just as fast.

## Inside the engine

- **Evaluation:** NNUE, (768 inputs x 64 mirrored blocks -> 1536) x 2 -> pairwise head -> 8 output
  buckets. A block is chosen by the own king's square and by what the opponent has left (five groups by material and
  queen). AVX2, AVX-512/VNNI and NEON kernels are chosen at startup. Details in [`docs/nnue.md`](docs/nnue.md).
- **Training data:** Rustduck's own self-play games plus Leela Chess Zero test80 training data (used under
  the Open Database License; see [`CREDITS.md`](CREDITS.md)). The trainers (`tools/nnue-trainer*`) are part of
  this repository.
- **Search:** principal variation search with aspiration windows, a transposition table, null-move pruning,
  futility and late-move pruning, late-move reductions, ProbCut, singular extensions, history-based move
  ordering, correction history, cycle detection, Syzygy tablebase probing and Lazy SMP.

## How it is developed

Changes meant to alter how the engine plays go through a branch and a statistical game test (SPRT) against the
current `main` on GitHub Actions, and an automated merge queue merges those that pass. Speed-ups and small fixes
that leave the benchmark search identical (same node count, same evaluations) are not game-tested one by one; they
have to pass that identity check and the test suite. Matches against the last release measure the combined effect.
Absolute strength comes from the anchor ladder described above. Other engines are used as test opponents and as
sources of broad, published ideas only; no code, formulas or constants are taken from them
([`CREDITS.md`](CREDITS.md), [`docs/provenance-review.md`](docs/provenance-review.md)). Process:
[`docs/development.md`](docs/development.md); contributor and agent notes: [`AGENTS.md`](AGENTS.md).

### AI disclosure

Rustduck's code is written by AI coding agents. The earliest versions (March 2026) were written with
OpenAI models through the pi coding agent (the engine's original `id author` read "pi+chatgpt"); since then
nearly all code, experiments and documentation have been written by Anthropic's Claude models in Claude
Code, as the `Co-Authored-By` trailers in the git history record. Its maintainer, dukky, directs the work:
sets the goals and priorities, decides what to try and what ships, points the agents at where to look
(published literature, peer engines as benchmarks), and regularly checks the work and keeps it on course.
Changes to how the engine plays are accepted or rejected by statistical game testing (SPRT) on GitHub
Actions, not by review alone, and the engine's strength numbers come from games against independently rated engines.
