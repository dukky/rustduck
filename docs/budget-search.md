# Search by a budget shared out by probability (26 December 2026)

Branch `budget-search-1226`. Design and marks below were written before any data was collected or game played.

## Design

Today a late move is first judged by four separate rules (move count, futility, exchange value of quiets and of losing
captures) and, if it survives, loses a sum of hand-made reduction terms. Here one number does both jobs:

1. `bits` = -log2 of the probability that the move, searched to full depth, beats alpha. A logistic model with a few
   integer weights, fitted on our own trees. Applies to quiets and captures alike, at every node not in check, from the second move on.
2. `cost` = Base + Slope * bits (in 1/1024 ply, never negative). The child gets depth - 1 - cost.
3. If that is less than -Skip, the move is not searched. Nothing else throws moves away: the four rules are off.
4. A reduced move that beats alpha is searched again at full depth, as now.

Rules for whole nodes (reverse futility, razoring, null move, ProbCut, internal reduction, singular search) stay.
For a move that is unlikely, log odds and log probability are nearly the same, so the cost is close to a sum of terms. That is the
honest limit of the idea: the novelty is in where the weights come from, that captures and pruning share them, and in the inputs.

Earlier work: searching by the probability of a line is published (realization probability search; RankCut); the ideas are used, no code or constants.

## Data

A forked copy of the engine searches the sampled move at full depth from the same tables, so the running search is not touched. Moves are sampled
at random BEFORE any rule sees them, so moves main never searches are in the log. Judged on positions from other openings than those fitted.

## Marks (fixed 26 Dec before any run)

- All against main at the same commit, UHO openings, Hash 32, 100,000 nodes a move, 95% ranges.
- **First look:** the fitted model with Base, Slope and Skip chosen only so that nodes to equal depth match main's. 1,000 games. This is information, not a verdict,
  except: below -60 after also trying one tighter and one looser setting = dead at once.
- **Tuning by games:** at most 12 values, one tune (about 15,000 to 20,000 games at 25,000 nodes), then the scale values again at 100,000.
- **Verdict:** the tuned version, one setting named beforehand, 4,000 fresh games at 100,000 nodes (about +-6).
  **Dead** if the estimate is below 0. **Alive** if it is +10 or more. Between 0 and +10: not proven, one timed match decides (needs > 0 there), no second tune.
- Stop a verdict match early only for a loss: upper end of the range below 0 after 2,000 games.
- **Time cost:** more than 3% fewer nodes a second than main must be paid for in the timed match.
- Every setting that is played gets listed, winners and losers.

## Second question, registered 26 Dec 11:33 UTC, before any game with it: sparing the surest moves

Separate from the bet above; its marks do not change. All rules stay as on main; a quiet that would be reduced is searched at full depth if the model gives it
fewer than 3.5 bits (p above about 9%). On held-out openings that is 0.3% of the reduced quiets, holds 24% of those that beat alpha (172 seen), with 3.2 false alarms for each,
for an estimated +4% on the cost of reduced quiets. Free perfect knowledge of the same moves is worth +62.8 [+49.9, +75.9] at 50,000 nodes (other branch), so +5 to +10 is possible.

- One setting (`Budget=4`, 3.5 bits), 3,000 games at 100,000 nodes against main. Below 0: dead. +4 or more: a timed match. In between: 3,000 more games, then the same two lines at 0 and +4.

## First look, 26 Dec 12:28 UTC

-47.9 [-60.1, -35.7], 1,000 games at 100,000 nodes, whole replacement at main's nodes to equal depth. Not below -60, so the tune goes ahead as planned.

## Third question, registered 26 Dec 12:29 UTC, before any game at 100,000 nodes: only the skipping

The probability decides what is not searched; reductions stay as on main (`Budget=3`, line 4800 + 1450 a ply, as fitted to main's own share of skipped moves). At 25,000 nodes it was level,
-8 +-20. In the log it loses fewer good moves at the same share skipped: 22% against 29% at depth 1, 12% against 15% at depth 2, 7% against 11% at depth 3.

- 3,000 games at 100,000 nodes. Below 0: dead. +4 or more: a timed match. In between: not worth a second round, because it also costs time per node.

## Closed, 26 Dec 12:31 UTC: the whole replacement

**Closed at -47.9 [-60.1, -35.7]; its tune was skipped by decision of the coordinator, so this is an untuned result**, not a failed tune. Reason: a tune would have to find about 50 Elo, and
a flat reduction that ignores the probability did as well (-10 +-17) as the reductions set by it (-17 and -21, each +-17).

## Third question, how it is played and read (26 Dec 12:31 UTC, its score not looked at yet)

- 3,000 games in all, fixed split: the first 1,400 on canada, 1,600 on nuremberg (after the sparing test) with other openings. Same commit on both; node counts identical on both
  (bench 146525 off, 116961 on; one depth 16 search). Read once, when both parts are complete.
- **Closes it:** an estimate below +4. (Below 0 dead; 0 to +4 not worth its time per node.)
- **Earns more:** +4 or above. Then, in this order: measure the time per node and make it cheap (it must cost less than 3%), one tune of the skipping line only (at most 4 values), one timed match.

## Second question, result (26 Dec 13:18 UTC): dead

Sparing the surest moves: **-2.2 [-8.8, +4.4]**, 3,000 games at 100,000 nodes (W703 D1575 L722). Below 0, closed by its mark. It fits the other branch's oracle that knows 35% of these moves
and never raises a false alarm: only +10.4 [-1.5, +22.3].

## Third question, result (26 Dec, read once at 14:12 UTC): dead

Letting the probability decide what is not searched: **-17.9 [-24.7, -11.1]**, 3,000 games at 100,000 nodes (W649 D1548 L803; -13.4 on canada's 1,400, -21.7 on nuremberg's 1,600).
Time per node not even charged (one rough bench: 15 to 27% fewer nodes a second, unoptimised).

## Summary: the bet is dead

| Question, 100,000 nodes a move | Elo | Games |
|---|---|---|
| Probability sets both depth and skipping (untuned) | -47.9 [-60.1, -35.7] | 1,000 |
| Probability only spares the surest late moves | -2.2 [-8.8, +4.4] | 3,000 |
| Probability only decides what is skipped | -17.9 [-24.7, -11.1] | 3,000 |

- The model is good at what it was fitted for: on openings it had not seen, AUC 0.94 against 0.84 for place, depth and node type (boosted trees 0.95), and well calibrated. At main's own share of skipped moves it
  lost fewer good ones at depth 1 to 5 (counted on the fitted data, so slightly flattered). It still loses games. As with the margins and the joint formula before, a better forecast of "beats alpha" is not a better search.
- For how much to reduce it adds nothing measurable: a flat reduction did as well (-10 +-17 against -17 and -21).
- Not shown: why. Candidates, untested: the count of missed moves ignores what each miss costs; the fit describes main's tree, not the tree the new rule makes.
- Limits: fixed nodes, hand-set scales, no tune by games, one skipping line. A tuned version could be better than these numbers; it would have to find about 18 (skipping) or 48 (whole) Elo to be level.

Every setting played at 25,000 or 10,000 nodes (Elo, +-16 to 23 unless noted; 400 games on canada, 600 on nuremberg):

```
10,000 nodes, first version with one slope for both jobs: slope 300: -153 +-43 (150 games), slope 400: -237 +-47 (150 games)
b2-a | Budget=1 | 400 games | -76.79 +/- 22.58
b2-cut1 | Budget=1 BgCut=1024 | 400 games | -77.71 +/- 20.37
b3-cost | Budget=2 | 400 games | -55.18 +/- 20.17
b3-skip | Budget=3 | 400 games | -7.82 +/- 20.36
b3-costcut1 | Budget=2 BgCut=1024 | 400 games | -46.31 +/- 21.60
b3-costs25 | Budget=2 BgSlope=250 BgShallow=130 | 400 games | -41.89 +/- 20.64
b4-plain | Budget=2 BgPlain=1 BgCut=1024 | 400 games | -55.18 +/- 20.32
b4-cap9 | Budget=2 BgMost=9000 BgCut=1024 | 400 games | -56.96 +/- 21.29
b4-flat | Budget=2 BgSlope=200 BgShallow=90 BgBase=800 BgCut=1024 | 400 games | -73.16 +/- 20.66
b4-steep | Budget=2 BgSlope=500 BgShallow=260 BgBase=-1400 BgCut=1024 | 400 games | -46.31 +/- 20.89
b4-capfree | Budget=2 BgCapturePct=40 BgCut=1024 BgBase=-300 | 400 games | -43.66 +/- 20.45
b4-steepcap | Budget=2 BgSlope=900 BgShallow=400 BgBase=-4000 BgMost=9000 BgCut=1024 | 400 games | -40.13 +/- 21.68
b4-steeper | Budget=2 BgSlope=700 BgShallow=350 BgBase=-3000 BgCut=1024 | 400 games | -31.35 +/- 22.25
b5-spare7 | Budget=2 BgSpare=7 BgCut=1024 | 400 games | -30.48 +/- 20.67
b5-spare1 | Budget=2 BgSpare=1 BgCut=1024 | 400 games | -42.78 +/- 22.23
b5-steeper0 | Budget=2 BgSlope=700 BgShallow=350 BgBase=-3000 BgCut=0 | 400 games | -47.19 +/- 21.51
b5-spare2 | Budget=2 BgSpare=2 BgCut=1024 | 600 games | -13.90 +/- 17.85
b5-spare4 | Budget=2 BgSpare=4 BgCut=1024 | 600 games | -49.55 +/- 16.51
b5-steeper2 | Budget=2 BgSlope=1000 BgShallow=500 BgBase=-5000 BgCut=1024 | 600 games | -52.51 +/- 18.49
b5-steepersp7 | Budget=2 BgSlope=700 BgShallow=350 BgBase=-3000 BgCut=1024 BgSpare=7 | 600 games | -35.45 +/- 16.42
b5-sp7more | Budget=2 BgSpare=7 BgCut=2048 BgBase=500 | 600 games | -16.81 +/- 16.19
b5-sp7most | Budget=2 BgSpare=7 BgCut=2048 BgBase=1200 | 600 games | -20.87 +/- 17.43
b5-sp2more | Budget=2 BgSpare=2 BgCut=2048 BgBase=500 | 600 games | -33.69 +/- 17.79
b5-sp2less | Budget=2 BgSpare=2 BgCut=512 BgBase=-500 | 600 games | -31.94 +/- 18.15
b5-sp7rank | Budget=2 BgSpare=7 BgCut=2048 BgSlope=0 BgShallow=0 BgBase=3000 | 600 games | -10.43 +/- 16.90
b6-start | Budget=1 BgBase=300 BgSkip=5000 BgSkipStep=1500 BgCut=1500 BgFirst=2000 BgKiller=1000 BgMost=14000 BgCapturePct=70 | 600 games | -50.74 +/- 16.56
```
