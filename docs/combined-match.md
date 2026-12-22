# Testing several search changes in one match

Status (22 Dec 2026): revised after two independent reviews, no games played. Branch `combo-factorial-1222`,
for testing only, never merged.
Tool `scripts/combined.py`, tests `scripts/test_combined.py`. Background: `docs/archive/fewer-games-2026-12-21.md` on
branch `process-fewer-games`.

## How it works

Four changes sit behind UCI switches in one binary. Each test gives side A some changes switched on and side B exactly
the others. Every game then says something about all four changes. Eight tests cover every way of splitting four changes
between two sides.

| Test | Change 1 | 2 | 3 | 4 | Block |
|---|---|---|---|---|---|
| 1 | A | A | A | A | 1 |
| 2 | A | A | B | B | 1 |
| 3 | A | B | A | B | 1 |
| 4 | A | B | B | A | 1 |
| 5 | A | A | A | B | 2 |
| 6 | A | A | B | A | 2 |
| 7 | A | B | A | A | 2 |
| 8 | B | A | A | A | 2 |

(The letter is the side that has the change on.) Within each block every two changes are on the same side in two tests
and on opposite sides in two, so their effects separate. Unequal results between tests leave small correlations; the analysis accounts for them.

- **Colours and openings:** OpenBench plays each opening twice with colours swapped. Each test draws its own openings from
  the same book.
- **Interactions between two changes are invisible here.** Half of the interaction is added to both effects, and the misfit
  check cannot see it. The sum of all four effects is still right. Only three-way interactions show up as misfit.
- **The design is fixed.** All eight tests are played with all four changes. Leaving a change out half way would change
  what the other effects mean, so the tool refuses such tests.
- **Speed cost of unused code** is the same on both sides, so it is not measured. The merge test does that.

## Match 1: calibration

The first version compared four changes with their old results. Most of those were small and uncertain, so a dead switch
could pass unnoticed (review: 54% for `cut-fail-1024`, 94% for the follow-up history). The new version uses four large
effects and measures each one twice in the same match: alone against main, and combined.

| Change | Expected (Elo) | Why |
|---|---|---|
| Slowdown: search at 1/1.6 speed | about -52 | about 76 Elo per doubling of nodes |
| Singular extensions off | about -26 | merged at +23.7 ±11.7; ablation -28.1 ±12.8, both on older versions |
| No hash cutoffs at PV nodes (main's rule) | about +25 | merged at +24.8 ±10.9 on 20 Nov; the switch brings the cutoffs back |
| No second slowdown (main's speed) | about +52 | the first slowdown with the sign turned round |

The expected sizes are for planning only. **The verdict does not use them, just the direction.** The last two changes are
"on" in main, so the four effects point in different directions and a mix-up shows.

| Block | Tests | Games each | What it gives |
|---|---|---|---|
| `single` | 4, one change each, against main | 1,000 | reference, about ±11 Elo |
| `1` and `2` | 8 combined | 400 | the same four effects, about ±7 Elo |

**7,200 games in all, fixed on 22 Dec before the first submission** (independent review; the design below was sized for 10,000). The reviewer
suggested 5,600, but there two swapped switches passed 11% of the time, over the 10% limit in `test_combined.py`; 7,200 keeps that limit. **Known limit, also written down before playing:** the two slowdowns do not compose exactly: each alone is about 1.6x, both together 2.7-2.9x instead of 2.56x, roughly -8 Elo of
interaction. A fail on agreement alone, with both slowdowns larger when combined, therefore does not prove a broken set-up. A precision of ±4 Elo needs 8,000 combined games; the calibration does
not need that precision, because its effects are large.

**Pass rule, fixed before the first game. All must hold:**

1. Exactly the twelve submitted tests, each once, as planned: commit, bench, options, block and row, finished, approved, not
   deleted, no crash, and pair counts that match the number of games. The tool gives no verdict otherwise.
2. In the combined match, each of the four effects has its known direction, with the 95% interval clear of 0.
3. Combined and single results agree: joint p >= 0.05 over the four differences, using their full covariance.
4. The eight combined tests add up: misfit p >= 0.01.

A test usually ends a few games above its target, because machines finish the batch they are on. All pairs played count, up to
200 games over; the overshoot does not depend on the results.

A fail is final for this match: no re-run until it passes. The printed reason says what to look into.

**How often it passes** (simulated, 2,000 matches per line; true sizes drawn around the expected ones, sd 6-7 Elo; the third line has 1,000 matches and fixed sizes):

| Set-up | Passes |
|---|---|
| Sound, no interactions | 94% |
| Sound, interactions of sd 1 / 3 / 6 / 10 Elo per pair | 92% / 89% / 70% / 41% |
| Sound, but singular only -15 and PV rule only +12 (interactions sd 0 / 3) | 90% / 83% |
| One switch dead everywhere: slowdown / singular / PV rule / second slowdown | 2.4% / 1.9% / 2.4% / 2.1% |
| One switch dead in the combined match only (same order) | 0% / 0.8% / 1.0% / 0% |
| One switch reversed in the combined match (each of the four) | 0% |
| Slowdown and singular swapped in the combined match | 4.0% |
| PV rule and second slowdown swapped | 4.8% |
| Any of the other four pairs swapped | 0% |
| All switches dead | 0% |
| Combined match shows half the effects | 0% |
| Combined match shows 3/4 of the effects | 13% |

What a pass does not show:

- **Two switches with their names exchanged in the engine.** Single and combined tests would then agree. The node-count
  check below rules that out for the search switches; the two slowdowns are the same code with opposite direction.
- **A mild shrinking of effects** (see the 3/4 line).
- **That a small effect is measured right.** All four effects here are large.
- **That real candidates do not interact.** It only shows that these four add up well enough.

## Match 2: real candidates

**This match only nominates. It merges nothing**, and it cannot see two-way interactions, so a nominated change may be worth
less on its own than it looks. The GitHub `ltc` gate decides.

| Change | Part of the search | Earlier result (Elo) |
|---|---|---|
| Adaptive reductions (`search-adaptlmr-r1`) | late-move reductions | -3.2 ±8.3, timed, unfinished (OpenBench test 46) |
| History stack (`search-hist-stack`) | quiet-move ordering | +2.5 ±4.0, timed |
| Null-move gap (`nmp-gap-200`) | null move | +1.1 ±2.5, timed |
| Qsearch capture history (`revisit-qs-caphist`) | capture ordering in qsearch and ProbCut | -0.8 ±8.3, fixed nodes |

**This list is not final, and the config blocks submission until it is.** Test 46 may settle adaptive reductions first. "Cheap
margins" was taken out: its table was fitted on half of the scoring set `val-g19`. It can come back once refitted on
training games.

Eight tests of 2,000 games, 16,000 in all, give ±2.8 Elo per change. After all eight, nominate a change at +2 or above for
the GitHub `ltc` gate, as one stack. That gate also covers interactions: it plays the nominated changes together against main.

| True gain | -3 | 0 | +1 | +2 | +3 | +5 |
|---|---|---|---|---|---|---|
| Nominated | 0% | 8% | 25% | 49% | 75% | 98% |

The table assumes no interactions. Reductions read the history that the stack updates, so those two are the pair most likely
to interact.

## Running it

Needs `OB_USER` and `OB_PASSWORD`, and no other open OpenBench test (a block is four tests, the lane's limit).

```bash
C=tests/combined/calibration.json
python3 scripts/combined.py plan $C --block single --submit
python3 scripts/combined.py plan $C --block 1 --submit       # when the block before has finished
python3 scripts/combined.py plan $C --block 2 --submit
python3 scripts/combined.py analyse $C
```

Each submission writes the test ids with their block and row to `tests/combined/calibration.manifest.json`: commit that
file. If a submission is interrupted, run the same command again at once; it adopts tests already created and adds the rest.

Without `--submit` it only prints the tests. Do not stop a test early, and ignore OpenBench's own Elo and colour for
these tests: each one mixes four changes. The desktop is left out because its very short clock distorts the
slowdowns and any time-management switch.

- **Switches must be listed by `uci`.** fastchess silently drops an option the engine does not declare. `TmOpponentClockPct`
  is not declared in main's release build, so testing it by option on main would have compared main with itself.
- **GitHub cannot run this as it stands:** `sprt.yml` has no per-side options. It would need two branches per test.

## Evidence

- Node counts: with all switches off the search equals main's (bench 121,535; 2,233,591 nodes at bench depth 15). Each
  search switch of match 2 gives the bench of the branch it came from (null-move gap: of that change applied to today's main).
  "Singular extensions off" and "PV cutoffs back" have no branch on today's code to compare with; both change the node count.
  The slowdowns leave it alone and cut the speed (measured on a busy laptop, so only roughly).
- That check caught a bug in "cheap margins" (since taken out): main's bulk futility drop of 21 Dec ignored its scaled margin.
  Any rebase of `ideas-a1-continue-cheap` has to handle it.
- Simulated matches with known truth: estimates unbiased, 95% intervals cover 95%, misfit test at its nominal rate.
- Real noise: 15 stored tests (1,600+ pairs each) were cut into eight parts and relabelled as this design. The 45 effects
  that should be zero had a spread of 1.02 standard errors, and 4.4% were beyond 1.96.
