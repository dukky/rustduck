# Testing several search changes in one match

Status (22 Dec 2026): ready to start, no games played. Branch `combo-factorial-1222`, for testing only, never merged.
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
and on opposite sides in two, so their effects separate exactly.

- **Colours and openings:** OpenBench plays each opening twice with colours swapped. Each test draws its own openings from
  the same book.
- **Interactions between two changes** add half their size to both effects. They stay invisible in blocks 1 and 2, but the
  sum of all four effects is still right. Three-way interactions show up as misfit.
- **A suspect pair** can get a third block (`--block hold`, eight tests), which also plays each of the two with the other
  held fixed and measures the interaction. 16,000 games give about ±5.6 Elo on it.
- **Speed cost of unused code** is the same on both sides, so it is not measured. The merge test does that.

## Match 1: calibration on known changes

| Change | Earlier result (Elo) | From |
|---|---|---|
| Failed-cut-node reductions on | -11.3 ±8.7 | queue, 60+0.6, 1,512 games |
| Opponent-clock term off (merged gain) | -5.5 ±4.0 | queue, 10+0.1, 6,336 games, sign turned round |
| Follow-up history on | +1.2 ±4.0 | OpenBench test 30, 10+0.1, 8,004 games |
| Singular extensions off (merged gain) | -25.7 ±8.6 | two 10+0.1 results on older versions, pooled |

Eight tests of 1,000 games, 8,000 in all, give **±4 Elo per change**: about 3.5 hours if OpenBench plays nothing else.

**Pass rule, fixed before the first game. All must hold:**

1. All eight tests finish with the planned settings and no crash (the tool refuses anything else).
2. The four estimates agree with the earlier results: joint p >= 0.05, and none more than 2.5 standard errors away.
3. Singular extensions off is found to be a loss (its whole interval below 0).
4. The eight tests add up: misfit p >= 0.01.

A fail is final for this match: no re-run until it passes. The printed reason says what to look into.

| If the truth is | The calibration passes |
|---|---|
| Method works, changes independent | 93% |
| Works, interactions of about 1 / 3 / 6 Elo per pair | 91% / 78% / 44% |
| Switches never reach the engine, or signs reversed | 0% |
| Effects come out at half size | 27% |

So a pass rules out a broken set-up. It cannot rule out a modest shrinking of effects, because the earlier results are
themselves uncertain.

## Match 2: real candidates

| Change | Part of the search | Earlier result (Elo) |
|---|---|---|
| Adaptive reductions (`search-adaptlmr-r1`) | late-move reductions | +2.3 ±6.0, fixed nodes |
| History stack (`search-hist-stack`) | quiet-move ordering | +2.5 ±4.0, timed |
| Null-move gap (`nmp-gap-200`) | null move | +1.1 ±2.5, timed |
| Cheap margins (`ideas-a1-continue-cheap`) | futility pruning | +3.0 ±6.5, fixed nodes |

Eight tests of 2,000 games, 16,000 in all, give ±2.9 Elo per change.

- After block 1 (±4): drop a change at -2 or below (`--drop NAME`). It is then off on both sides in block 2.
- After block 2: nominate a change at +2 or above for the GitHub `ltc` gate, as one stack.

| True gain | -3 | 0 | +1 | +2 | +3 | +5 |
|---|---|---|---|---|---|---|
| Nominated | 0% | 9% | 24% | 50% | 75% | 98% |

The two reduction-related changes are the suspect pair: reductions read the history that the stack updates. If both are
nominated, the `ltc` gate tests them together, which answers the question that matters. Play the hold block only if that
gate fails.

## Running it

Needs `OB_USER` and `OB_PASSWORD`, and no other open OpenBench test (a block is four tests, the lane's limit).

```bash
python3 scripts/combined.py plan tests/combined/calibration.json --block 1 --submit
# when the four tests have finished:
python3 scripts/combined.py plan tests/combined/calibration.json --block 2 --submit
python3 scripts/combined.py analyse tests/combined/calibration.json <the eight test ids>
```

Without `--submit` it only prints the tests. Do not stop a test early, and ignore OpenBench's own Elo and colour for
these tests: each one mixes four changes. The desktop is left out because its very short clock distorts the
time-management switch.

- **Switches must be listed by `uci`.** fastchess silently drops an option the engine does not declare. `TmOpponentClockPct`
  is not declared in main's release build, so testing it by option on main would have compared main with itself.
- **GitHub cannot run this as it stands:** `sprt.yml` has no per-side options. It would need two branches per test.

## Evidence

- Node counts: with all switches off the search equals main's (bench 121,535; 2,233,591 nodes at bench depth 15). Each
  search switch alone gives the bench of the branch it came from (null-move gap: of that change applied to today's main).
  "Singular extensions off" has no old branch to compare with.
- That check caught a bug: main's bulk futility drop (21 Dec) ignored the scaled margin of "cheap margins". The switch
  handles it; a rebase of `ideas-a1-continue-cheap` needs the same fix.
- Simulated matches with known truth: estimates unbiased, 95% intervals cover 95%, misfit test at its nominal rate.
- Real noise: 15 stored tests (1,600+ pairs each) were cut into eight parts and relabelled as this design. The 45 effects
  that should be zero had a spread of 1.02 standard errors, and 4.4% were beyond 1.96.
