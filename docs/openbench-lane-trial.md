# OpenBench or GitHub Actions: who tests what (proposal, 22 Dec 2026)

Status: **proposal for the owner, nothing changed yet.** Data read at 22:32 UTC on 21 Dec from the OpenBench database
(41 tests) and the queue log (1,055 rows).

## Recommendation

**Option B, as a one-week trial: OpenBench becomes the screening lane, GitHub keeps every merge.** A search candidate
gets one timed OpenBench SPRT that stops by itself. If it passes, it goes to the GitHub `ltc` gate as today. Tuning (SPSA) and
diagnostics also run on OpenBench. Non-net STC tests leave GitHub.

| Option | What changes | For | Against |
|---|---|---|---|
| A. Tidy up only | OpenBench stays a side tool; one priority level, a limit on open tests | No risk | Screens still end by judgement; GitHub still runs search STCs |
| **B. Screening lane** | OpenBench screens by SPRT and tunes; GitHub accepts | About half the GitHub hours per search candidate; merge rule unchanged | Screens reject many small real gains |
| C. OpenBench can merge | An OpenBench STC pass merges, GitHub verifies at LTC | A second merge lane | Slower than GitHub's STC, needs queue code, thin evidence that the two agree. Revisit after the trial |

## Which test runs where (option B)

| Work | Where | Why |
|---|---|---|
| Search STC screens | OpenBench | 369,000 games and 80 of 249 queue test hours since 7 Dec went on these (26 tests) |
| SPSA tuning | OpenBench | Needs a live server, not a verdict |
| Fixed-node diagnostics | OpenBench | Only for changes that do not alter speed; never nominates a merge |
| Net gates and net STCs | GitHub | Short there (0.3 h), and the hardware mix matters for nets |
| LTC, `ltc-nonreg`, `verify`, `ltc-check` | GitHub | 60+0.6 would run at about 380 games/h on the five VPS, against 1,115 on GitHub |
| Speedups, CCRL ladder, ladder deltas | GitHub | Bench/evalhash checks and paired seeds already live there |

## Capacity

| | GitHub queue | OpenBench |
|---|---|---|
| 10+0.1 | median **6,400 games/h**, about 7,000 when nothing else runs | **about 2,400/h** on the five VPS (6,764 games in 2.8 h) |
| 60+0.6 | median 1,115 games/h | about 380-400/h (estimate: STC / 6) |
| Mixed work, 21 Dec 15:52-22:32 | - | 3,680/h, with the desktop on 6 threads for most of it |
| When shared | drops to 900-3,000/h beside a ladder | split between open tests |

- OpenBench is about **a third** of GitHub's STC rate, not the 70-80% in `plan.md`. That figure fits only a queue that
  is sharing its runners.
- With the desktop worker on two threads, expect about 2,700-2,800/h (estimate).
- The 13 tests open now need roughly 70,000 STC-equivalent games, about **26 hours** (estimate; the SPSA tune is 21,000 of them).

## Differences that matter

1. **The bounds are in different units.** The queue uses logistic Elo; OpenBench's SPRT uses normalised Elo. On our
   10+0.1 games 1 Elo is 1.9 nElo (about 2.05 at 60+0.6). Typing the queue's `[0, 5]` into OpenBench tests for a gain half as big
   and needs about 27,000 games on a null change instead of 7,000. **The equivalent of our `[0, 5]` is `[0, 10]` nElo.**
2. **OpenBench's SPRT has no game cap and no cap rule.** It checks every 30 seconds; the queue checks after each wave.
3. **OpenBench's "10+0.1" is a shorter test.** Time is scaled to a 490k nodes/s reference. The GitHub runners bench at about
   1.1M (26 shards, range 0.77-1.69M), so an OpenBench game gets about 45% of the nodes. Raising the reference to match would
   halve the game rate. Keep 490k for screens, and do not call the two time controls equal.
4. **Win adjudication differs:** 400 cp on OpenBench, 600 cp on GitHub. The lane script uses 600.
5. **Hardware.** The VPS are AVX2 only; GitHub is a mix with many AVX-512 machines; the desktop is AVX-512.
   Splitting 12 tests into desktop and VPS games shows no difference (chi-square 7.5 on 12 degrees of freedom), but most
   splits are small.
6. **The desktop on two threads gets about 3+0.03 s per game.** The default 10 ms move overhead is then a third of the increment. Keep
   time-management tests off it (`--haswell-only`).
7. **Hash and book:** Hash 256 and the UHO book on both. Older OpenBench tests used Hash 16 or 64, and the submit
   helper on the server still defaults to 16.
8. **SHAs:** OpenBench stores the commit when a test is created, so results are pinned. The risk is choosing the wrong base;
   the script always uses the branch's fork point.

**Do the two systems agree?** Three changes ran on both, with noise of about 4-5 Elo on each difference:

| Change (10+0.1, Hash 16) | OpenBench | GitHub |
|---|---|---|
| main vs the 17 Dec main | +18.7 [11.3, 26.1] | +26.9 [19.5, 34.4] |
| `search-improving-static` | -5.2 [-10.9, +0.5] | -3.1 [-8.6, +2.4] |
| `threat-net-ci` | +7.2 [-0.9, +15.4] | -0.4 [-4.2, +3.3] |

They are consistent (chi-square 5.3 on 3 degrees of freedom), but this is weak evidence: it cannot rule out a 5 Elo offset.

## Stopping rule for screens

**SPRT `[0, 10]` nElo, 10% error each way, 10+0.1, Hash 256. Nobody stops a screen early.** At 16,000 games without a
verdict (about 1-6% of screens) it counts as a fail and is stopped.

Simulated from our own game-pair statistics:

| True gain (Elo, 10+0.1) | -3 | 0 | +2 | +3 | +5 |
|---|---|---|---|---|---|
| Screen passes | 1% | 9% | 35% | 54% | 87% |
| Average games | 2,600 | 4,500 | 6,000 | 6,100 | 4,800 |
| Queue `stc` passes, for comparison | 0% | 4% | 34% | 63% | 97% |
| Queue `stc` average games | 5,200 | 9,700 | 13,400 | 13,400 | 9,500 |

Whole path to a merge, averaged over candidates:

| Path | GitHub h per candidate | OpenBench h | Elo merged per candidate | Elo per GitHub h |
|---|---|---|---|---|
| LTC only | 5.1 | 0 | 0.27 | 0.05 |
| GitHub STC, then LTC | 2.2 | 0 | 0.21 | 0.09 |
| **OpenBench `[0, 10]`, then LTC** | **1.0** | **1.8** | **0.19** | **0.19** |
| OpenBench `[-4, 8]`, 6,000-game cap, then LTC | 2.0 | 1.4 | 0.23 | 0.11 |
| Fixed 3,072 games, forward if positive | 2.6 | 1.3 | 0.24 | 0.09 |

This assumes true gains spread as mean -0.5, standard deviation 2.5 Elo (an assumption, not a measurement), the same nElo
at LTC, and uncontended speeds. The looser screens keep more small gains but cost twice the GitHub time. Choose one of
them if we run short of candidates rather than GitHub hours.

**The 21 Dec case.** `search-followup-hist` was stopped at +4.8 [-1.8, +11.3] (fixed nodes, 3,118 games) while
`search-evaldiff-hist` went on to a timed test with +5.2 [-0.4, +10.8] (4,002 games). Under this rule neither had
reached a verdict (LLR 1.0 and 1.7, bound 2.2), so both would have kept playing. Both screens would also have been timed
from the start. (`plan.md` gives wider intervals for `search-evaldiff-hist` because it ignored game pairing.)

## Starvation

OpenBench gives every machine to the highest priority level. Test 20 got **no games in 9 hours**, test 22 none in 8,
test 25 none in 6.6.

**Scheme: one priority level, equal weights, at most four open tests (tunes included).** Everything else waits in a list,
not on the server. In a simulation of the assignment rule, four equal tests got 20-29% of the games each and none waited more
than 20 minutes.

- **Weights ("throughput") do not solve it.** With seven normal tests and one at quarter weight, the light one got nothing
  in 48 simulated hours: with six machines, an idle normal test is always preferred.
- **Urgent work:** pause or finish another test, rather than raise a priority.

## Audit trail and merging

Today's trail has gaps: 10 of 41 tests have no creation event, 16 tests ended by hand with no stop event, and priority changes were
not logged, because scripts wrote to the database directly. A fixed-games test also shows as "passed" whenever wins are at least
equal to losses, so its colour means nothing.

In the trial:

1. `scripts/ob_lane.py new <branch> --why "<question>"` prints the standard test with both SHAs and benches. `--submit`
   creates it, and refuses if four tests are open or priorities differ.
2. OpenBench stops the test at a bound.
3. `scripts/ob_lane.py verdict <id>` reads the result, flags any non-standard setting, and prints one JSON row for
   `tests/openbench-log.jsonl`. A test stopped by hand is recorded as `stopped`, never as a pass.
4. On a standard pass, the coordinator adds `<branch>:ltc` to the GitHub queue. The queue rebases, runs its checks and merges
   as now.
5. A failed branch is not screened again without a new reason written down. Any retest reports the pooled result.

For option C the queue would also need a mode that checks the tested SHA, the base's engine files and the settings before
merging.

## One-week trial (from the owner's yes)

Start with two controls through the lane: a known gain (`main` vs the 17 Dec main) and a known loss
(`cut-fail-1024` against its own fork point, -11.3 at LTC). Both need `--exact-base`. Then every new search candidate goes through it.

| Adopt if all hold | Drop or redesign if any holds |
|---|---|
| Both controls give the right verdict | A control is wrong, and wrong again on a repeat |
| Every screen ends at a bound or the 16,000-game limit | Two or more screens are stopped by judgement |
| No open test goes 3 hours without games | A test starves again |
| Every forwarded branch has a log row with standard settings | Two or more tests are void through wrong settings or SHAs |
| At least 6 candidates screened, with no non-net search STC on GitHub | Fewer than 6: extend by a week, do not adopt |

A week cannot show that screens pick better candidates; perhaps one to three will reach a merge. It tests whether the process
runs without intervention. Compare LTC pass rates after about 20 forwarded branches.

## Decisions for the owner

1. **Run option B for a week?** Recommended.
2. **Clear the 13 open tests first?** The lane cannot start with a limit of four until they finish or some are withdrawn. Recommended:
   let the idea screens finish, then choose which three of the rest to keep.
3. **Strict or loose screen?** Recommended: strict `[0, 10]`, because GitHub hours are scarcer than candidates.

## Evidence and limits

- Error rates: simulation, 2,500-6,000 runs per point. The LLR formula used matches OpenBench's own code to within 0.03 on
  five real results.
- Rates: queue figures are games divided by dispatch-to-verdict time. OpenBench LTC and two-thread desktop rates are
  estimates.
- `scripts/ob_lane.py`: seven offline tests, dry runs of `new` (both controls included), and a live read of `verdict`. **`--submit` has never been run.**
