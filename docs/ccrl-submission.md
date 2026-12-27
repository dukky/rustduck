# CCRL submission

What CCRL testers need from the engine (Rustduck; crate and binary
`rustduck`, repository `dukky/rustduck`, formerly `dukky/rustfish`), how to cut a release that gives it to
them, and what is left before the next one. Updated 26 Dec 2026.

Rustduck 1.0 shipped on 13 Dec 2026. The next release is 1.1: see "Release 1.1" below; its notes are
drafted in [`release-notes-1.1.md`](release-notes-1.1.md).

## What testers need
CCRL testers mostly run Windows GUIs (Cute Chess, Arena, Banksia) and download
binaries; few build from source. A submission should point them at one page:

- **Release page:** `https://github.com/dukky/rustduck/releases/latest` (each
  tag `v*` produces one; see below).
- **Binaries** attached to every release (built by
  `.github/workflows/release.yml`):

  | File (`<name>-<version>-...`) | Platform | CPU requirement |
  |---|---|---|
  | `windows-avx2.exe` | Windows | AVX2/BMI2 (Haswell, Zen 1 or newer) |
  | `windows-compat.exe` | Windows | POPCNT/SSE4.2 (most CPUs since 2009) |
  | `linux-avx2` | Linux | AVX2/BMI2 |
  | `linux-compat` | Linux | POPCNT/SSE4.2 |
  | `linux-aarch64` | Linux ARM64 | none |
  | `macos-arm64` | macOS, Apple Silicon | none |
  | `macos-x86-64` | macOS, Intel | AVX2 (every Mac on a supported macOS) |

  `<name>` is Cargo.toml's package name. Testers should prefer `avx2`, falling
  back to `compat` if it will not start. AVX-512/VNNI kernels are chosen at
  runtime, so there is no separate AVX-512 binary. The UCI loop runs on an
  8 MB-stack thread (Windows gives the main thread only 1 MB); the Windows
  builds are also linked with `/STACK:8388608`.
- **Bench signature:** the release notes list the `bench` node count of each
  binary. All binaries should report the same count; a tester can type
  `bench` in a console to check that a download is the right build.

### UCI behaviour (as of this branch, read from `src/main.rs`, `src/uci.rs`, `src/search.rs`)
- `id name Rustduck <major.minor>` (e.g. `Rustduck 1.0`; the full
  `x.y.z` only when the patch is not 0), `id author dukky`. The version comes
  from Cargo.toml.
- Single thread by default (`Threads` default 1). CCRL runs most lists at one
  thread, so nothing needs setting.
- `go` supports `wtime/btime/winc/binc/movestogo`, `movetime`, `depth`,
  `nodes` and `infinite`.
- `stop` works: stdin is read on its own thread (`spawn_input_reader` in
  `src/uci.rs`), which flags the running search to stop. The search checks the
  flag and answers with `bestmove`. `go infinite` searches until `stop`.
  `isready` is answered during a search, too.
- No pondering (no `Ponder` option). CCRL usually tests with ponder off.

### UCI options
| Option | Type | Default | Notes for testers |
|---|---|---|---|
| `Hash` | spin 1-2048 | 256 | TT size in MB; testers set their standard size |
| `Threads` | spin 1-32 | 1 | |
| `Clear Hash` | button | | |
| `Move Overhead` | spin 0-5000 | 10 | ms kept back per move for GUI/network lag |
| `OwnBook` | check | false | built-in opening book; off by default, as CCRL expects |
| `BookStyle` | combo `normal`/`grinder`/`chaos` | normal | only matters with OwnBook on |
| `BookFile` | string | empty | external book path |
| `EvalFile` | string | empty | load a net file instead of the embedded one; leave empty |
| `UseNNUE` | check | true | off = hand-crafted eval (much weaker); leave on |
| `FtStore` | combo | auto | net storage format, for our own tests; leave at `auto` |
| `SyzygyPath` | string | empty | Syzygy 3-4-5(-6-7) tablebase directory; optional |
| `SyzygyProbeLimit` | spin 0-7 | 5 | max pieces to probe |

Search and time-management tuning options (`FutilityMarginD1..D2`,
`ReverseFutilityMarginD1..D3`, `Null*`, `Threat*`, `Lmp*`, `Lmr*`,
`SeNegativeExtension`, `NodeTm*`, `Rule50Div` and the `src/tunables.rs`
set) are **not listed** in release builds (3 Dec), so GUIs show only the 12
options above. `setoption` still accepts them in every build; SPSA builds
(`cargo build --features tune`) list them.

`OwnBook` defaults to off and the `uci` output says so (fixed in
`1b3d81d`, 2026-11-10), so testers need not change anything.

## How CCRL normalises time, and our ladder's `normalise`
- CCRL Blitz is "2'+1" on an Intel i7-4770k". Testers use the Stockfish 10
  `bench` to find their machine's equivalent time control. Hash is 128 or
  256 MB, ponder is off, and 4-6 piece tablebases are used
  (https://computerchess.org.uk/ccrl/404/about.html).
- CCRL publishes no official reference speed. A CCRL member posted 1,917,886
  nps (bench 3939338) for an i7-4770k; another tester's i7-2600k gave
  1,308,750 nps. CCRL stopped using the Crafty bench
  (https://talkchess.com/viewtopic.php?p=918869). Nothing public says whether
  testers bench with the machine idle or loaded, or how many games they run
  at once per machine.
- Our CI plays raw wall-clock time controls on 4-vCPU GitHub runners. The CPU
  varies by job: EPYC 7763, 9V74 and 9V45, Xeon 8370C and 8573C. Each runner
  plays `nproc` = 4 games at once.
- Every game workflow (ladder, SPRT, SPSA, peer match) now writes a runner
  profile to each shard's job summary and `runner-*.json`
  (`scripts/runner_profile.py`). The profile has the CPU, the L3 that lscpu
  reports (the VM's view), the concurrency, the L3 per concurrent game, and a
  rustduck `bench` run alone and under full load.
- `ccrl-ladder.yml -f normalise=ccrl` builds Stockfish 10 (sf_10 tag, bmi2) on
  each shard. It takes the median of 3 single-threaded benches, then scales
  the clock by factor = 1917886 / measured nps. For example, 120+1 becomes
  `120f+1f`. `normalise=loaded` instead uses the mean nps of `nproc`
  simultaneous benches, which includes contention for shared L3 and memory.
  The factor goes into the job summary and `runners.json`, and the ladder log
  row records `normalise` and `tc_factor_mean`. The default (`off`) is
  unchanged.
- SPRTs: keep raw time controls and only log the runner profile. Both engines
  in an SPRT share each runner, so runner speed does not bias the comparison.
  Scaling would make the time control differ between shards and waves, and
  would break comparisons with past SPRT results. The exception is changes that
  trade speed for knowledge, such as net size: check those per CPU model using
  the logged `runner-*.json`.

## Release 1.1

### Checklist
Texts: [`release-notes-1.1.md`](release-notes-1.1.md) (full notes), [`release-1.1-page.md`](release-1.1-page.md)
(release page) and [`release-1.1-forum.md`](release-1.1-forum.md) (announcement). Everything is on
`release-1.1-prep-asp-1226`: engine `ddd1b1a1` (rated; `6bd92fd1` plus the search-window fix), version 1.1.0, bench 146525. A tag only makes a draft; nothing
publishes itself.

- [x] Version, notes, credits and provenance (26 Dec).
- [x] Rating run [51975515470](https://github.com/dukky/rustduck/actions/runs/51975515470): 3715.0 [3709.0, 3721.0], no losses on
      time, lower bound at least 3700 as the rule asks. It played `6bd92fd1` (0172b9e0), **without the search-window fix**. The
      run before it, on `4cb09edb`: 3714.6 [3708.9, 3720.4]
      ([51900858690](https://github.com/dukky/rustduck/actions/runs/51900858690)).
- [x] Long matches (60+0.6) of the parts new since `e5678c94`: see `provenance-review.md`, 5h and 5k.
- [x] Syzygy: 3-5-piece positions played out against the tables, no result given away.
- [x] Trial build without the fix [51943310947](https://github.com/dukky/rustduck/actions/runs/51943310947): every build green, seven files, bench 146525, both `avx2` files
      profile-guided. The arm64 Mac file was run on an M3, the Windows `avx2` file on a Ryzen 9600X (40 games at 5+0.05, no time losses).
- [x] Match against 1.0 at 60+0.6 (a health check, not a gate), runs
      [51941762547](https://github.com/dukky/rustduck/actions/runs/51941762547) and
      [51949852860](https://github.com/dukky/rustduck/actions/runs/51949852860): 1,036 games, +85.5 [+75.4, +95.7], 370 wins,
      546 draws, 120 losses; no crash, time loss or illegal move. It played the plain build.
- [x] Fix for slow moves once the tables have decided the root (`6bd92fd1`), reviewed. The match above was played without it.
- [x] Fix for hundreds of repeated searches after a mate or tablebase score (`9e1d5dbc`, `ddd1b1a1`), reviewed.
- [x] Check games of the released build against `6bd92fd1`, tablebases on for both, 10+0.1, bounds -5 and 0: passed, +1.6
      [-3.4, +6.6], 4,096 games. Endings of 6 to 9 pieces: -0.1 [-0.5, +0.3], 5,200 games.
- [x] Rating of the exact released engine `ddd1b1a1`: **3716.0 [3710.1, 3722.0]**, 3,000 games, no losses on time. Run
      [52029845174](https://github.com/dukky/rustduck/actions/runs/52029845174) played 2,700; three of its 30 parts stopped on a failed
      download before a game was played and were replayed: [52035599200](https://github.com/dukky/rustduck/actions/runs/52035599200),
      [52044941090](https://github.com/dukky/rustduck/actions/runs/52044941090) and
      [52045772580](https://github.com/dukky/rustduck/actions/runs/52045772580). One fit over all the games.
- [x] Trial build [52020667889](https://github.com/dukky/rustduck/actions/runs/52020667889) of `ddd1b1a1`: green, seven files, bench
      146525, both `avx2` files profile-guided; the arm64 Mac file run on an M3 (bench, perft, one tablebase ending).
- [x] Owner: yes to tag (27 Dec).
- [x] Published 27 Dec 2026, 10:40 UTC, on the owner's word. The Windows `avx2` file played 200 games against 1.0 in Cute Chess on a Ryzen 9600X without a fault.

### Release day, build ddd1b1a1
1. Tag the branch and push the tag (owner). This builds and drafts, 10 to 30 minutes; it does not publish.
   The tagged commit's message must not contain the marker that skips CI, or GitHub does not start the build:
   ```bash
   git fetch origin && git tag -a v1.1 -m "Rustduck 1.1" origin/release-1.1-prep-asp-1226 && git push origin v1.1
   ```
2. Check the draft: 7 binaries and `SHA256SUMS`, every bench 146525, both `avx2` files "profile-guided build". The arm64 Mac
   file is built on an Intel Mac and not run there. Run it on an Apple Silicon Mac, then say so in the table:
   ```bash
   gh release download v1.1 -p '*macos-arm64' -D /tmp/r11 && chmod +x /tmp/r11/*
   printf 'uci\nbench\nquit\n' | /tmp/r11/rustduck-1.1-macos-arm64 | grep -E '^id name|Nodes searched'
   gh release view v1.1 --json body -q .body |
     sed 's/not run on the builder, an Intel Mac/146525, built on an Intel Mac, run on an M3/' > /tmp/r11/table.md
   git show v1.1:docs/release-1.1-page.md | cat - /tmp/r11/table.md > /tmp/r11/body.md
   gh release edit v1.1 --title "Rustduck 1.1" --notes-file /tmp/r11/body.md
   ```
3. Publish (owner): `gh release edit v1.1 --draft=false --latest`
4. Afterwards: merge the branch to `main` over SSH (it changes `release.yml`); a row in `docs/releases.json` (the dashboard
   reads it), `plan.md`, the announcement (owner). If `main` has a newer engine by then, keep its `Bench:` line the newest:
   the merge commit must carry the bench of the merged tree.

If a build fails, no draft appears. If GitHub gave a job no machine, use "Re-run failed jobs" on the run. Otherwise delete the
tag, fix, tag again: `git push --delete origin v1.1 && git tag -d v1.1`.

### If another build is released
For example a build with a newer network, a day later.

1. Choose the build, write its full SHA, games and pass rule in `plan.md` before the run, then rate it (200 games against
   each of 15 opponents = 3,000):
   `python3 scripts/ci.py ladder --sha <full sha> --games 200`
   This is attempt 2: see "Repeats" below for the stricter bound proposed, which the owner has not decided. Publish both
   results.
2. Move the release commits onto it, then set the new bench number (the third command prints it) and SHA where the last
   one finds the old ones:
   ```bash
   git switch -c release-1.1-prep-r3 <full sha>
   git cherry-pick 6bd92fd1..0172b9e0
   cargo build --release && printf 'bench\nquit\n' | ./target/release/rustduck | grep 'Nodes searched'
   grep -rnE '146525|4cb09edb|6bd92fd1|ddd1b1a1' docs/release-notes-1.1.md docs/release-1.1-*.md docs/ccrl-submission.md docs/provenance-review.md
   ```
   Commit with a `Bench: <nodes>` line. The workflow compares every binary with the newest such line.
3. Re-read `git log ddd1b1a1..<sha>` and correct the network lines, the file size, the credits (does the shape or the
   data come from a new source?) and the provenance table.
4. Trial build, owner's Windows check, then the steps above with the new branch and SHA.

### The deciding ladder
Registered 21 Dec: one CCRL ladder on a build chosen before the run, 1,500 games, Hash 256, the queue's 15 anchors;
release if the 95% lower bound is at least 3700; no second run on the same build. The registration does not state the
rest; we take the queue's settings: 120+1, clock scaled to the runner (`loaded`), Syzygy 3-4-5. The command (`--games` is
per anchor, so 100 = 1,500 games):

```bash
python3 scripts/ci.py ladder --sha <full sha> --games 100
```

Chance to pass (lower bound >= 3700) by true rating on our scale. The interval includes the anchors' own rating errors;
game noise is scaled from the 4,500-game ladder of 22 Dec (2.2 Elo). Time is estimated from what our ladders used (about
0.025 job-hours a game, at most 18 jobs at once) on an otherwise idle queue; the 4,500-game one took 10 h beside other runs:

| Games | Needs a measured | True 3700 | 3705 | 3710 | 3715 | Time |
|---|---|---|---|---|---|---|
| 1,500 | 3707.9 | 2% | 24% | 70% | 96% | about 2.5 h |
| 3,000 | 3705.8 | 2% | 39% | 92% | >99% | about 5 h |
| 4,500 | 3705.0 | 2% | 50% | 98% | >99% | about 7.5 h |

Games needed for an 80% chance: about 14,100 if the true value is 3705, 2,000 at 3710 and 800 at 3715 (for 50%: 4,500,
900 and 390).

**Repeats (proposal, owner to decide).** Every extra look is another chance to pass by luck: on 19 Dec a 600-game run
gave 3713 [3700, 3725], and 1,500 games on the same play that night gave 3695. So:
- One attempt per build, its size fixed before it starts; no acting on a partial result, no adding games, no pooling
  with other ladders. Other ladders on `main` stay progress checks and can never release.
- A new attempt needs a new build whose merges since the last attempt are measured gains (paired delta or SPRTs), not a
  ladder that came out high.
- Attempt 1 uses the registered 95% interval (1.96 standard errors). Each repeat halves the accepted false-pass chance:
  2.24 for attempt 2, 2.50 for attempt 3, 2.73 for attempt 4. However many attempts there are, the chance of releasing a
  build that is really at or below 3700 stays under 5%. At 3,000 games this asks for only 0.9 Elo more on attempt 2 and
  1.6 more on attempt 3.
- Publish the ordinary 95% interval, the attempt number and every failed attempt.

### Profile-guided `avx2` files
The `avx2` files are built with a profile (`scripts/build-pgo.sh`), which needs a runner that has every SIMD path. The
workflow tries 8 Linux and 12 Windows runners. On 22 Dec 2 of 5 and 1 of 5 fitted, on 26 Dec 5 of 8 and 3 of 12; if all tries fail,
the plain build ships instead, with a warning. The profile covers both settings of `RUSTDUCK_FEWER_LINES` (Intel uses 1, AMD
0); the script stops if they ran the same code. `bench` and `evalhash` of the profiled file must equal the plain build's, or
its job fails. If the draft says "plain, not PGO" for a file, delete the draft and use "Re-run all jobs" on the run, or accept
the plain file (2-4% slower).

## Cutting a release
1. Make sure `main` is green (CI) and the commit you want is on it.
2. Tag it and push the tag (owner):
   ```bash
   git tag -a v1.1 -m "Rustduck 1.1"
   git push origin v1.1
   ```
3. The `Release` workflow builds the seven binaries and smoke-tests each:
   `uci` (CRLF input), `go depth 8`, `perfttest`, and `scripts/check_bench.py`
   (the `bench` count must equal the newest `Bench:` trailer). The arm64 Mac
   file is built on an Intel Mac and has to be run by hand (see "Release day"). It then
   **drafts** the GitHub release `v1.1` with the binaries, `SHA256SUMS` and
   the bench counts in the notes. Nothing is published: review the draft on
   the releases page and press "Publish". If any build or smoke test fails,
   no draft is created. Fix it, delete the tag
   (`git push --delete origin v1.1 && git tag -d v1.1`) and tag again.

To test the workflow without a release, run it by hand from the Actions tab
(or `gh workflow run release.yml --ref <branch>`; `-f version=...` sets the
file names, `-f measure_tiers=true` also times an x86-64-v4 build against v3
on AVX-512 runners). In that mode it uploads the binaries as workflow
artifacts only. It creates no release and no tag.

## Settled for 1.0
Licence (Apache-2.0), identity, unsigned binaries, hidden tuning options, `OwnBook` off, the rename, provenance
review and the Lc0 data notice (`CREDITS.md`, README, release notes; never "from scratch"). Details are in this file's
history before 22 Dec.
