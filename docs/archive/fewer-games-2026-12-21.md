# Fewer games per decision (21 Dec 2026)

Offline study: stored results and simulation, no new games. Tool `scripts/fewer_games.py` (stdlib),
tests `scripts/test_fewer_games.py`, data `tests/fixed-vs-timed.json`. Intervals are 95%.

## Recommendation, ranked

| # | Change | Expected saving in games | Evidence |
|---|---|---|---|
| 1 | Test 4-8 unrelated toggles in one match, **complement design** (side A has a random half on, side B exactly the other half) | per correct accept: **k=4 about 49% (47-57), k=6 59% (57-68), k=8 65% (61-75)**; range = simulated interaction assumptions with sd <= 1 | simulation only; needs one calibration match on known changes |
| 2 | Drop the 200k-node screen for search changes; go straight to a timed SPRT | screens of 2,000-4,000 games return **15-41% less Elo per game** than no screen at a fixed/timed correlation of 0.35; at 0.70 between 37% less and 15% more | history (weak: 16 pairs) plus simulation |
| 3 | CI resign score 600 -> 400 (OpenBench already uses 400), draw rule from move 34 with 6 moves | 0% games, **about 5% game time** | replay of 23,000 CI games; 0.3% of STC and 0.1% of LTC results change |

**Does not help:** opening-difficulty control variates, history of past results per opening, opening
filters or weights within the UHO book, sharing openings or a control arm between tests, and factorial
designs that play "random half on" against plain main (the wording in plan.md).

## 1. Fixed nodes against timed play

32 candidates have both results: 17 search (one is an ablation, left out below), 6 nets of about
equal speed, 9 nets with a large speed change (their gap is mostly speed).

| Group | Pairs | Raw timed - fixed | Same sign |
|---|---|---|---|
| Search | 16 | -6.9 ±3.0 | 9 |
| Nets, similar speed | 6 | -5.4 ±3.6 | 5 |
| Nets, speed changed | 9 | -40.0 ±5.8 | 3 |

- **About half of the search gap is selection.** True fixed-node effects of screened ideas have mean
  +0.5 and sd 3.25, so a +5 screen is mostly luck. Conditioning on the screen result and shrinking it
  leaves a shift of **-3.5 [-6.0, -1.0]** (slope 1), or -2.5 [-6.0, +0.5] with a free slope of
  0.5 [-0.6, 1.6], and a scatter of 3-4 Elo between ideas.
- **The rest is at long time control.** Timed at 10+0.1 (9 pairs) the shift is -1.5 [-4.0, +1.5], not
  shown to differ from 0; at 60+0.6 (7 pairs) -6.0 [-10.0, -1.5]. STC passes shrink at LTC too:
  -3.5 [-6.0, -1.0] over six changes. So this is not specific to fixed nodes.
- **What a screen tells us:** after +6 ±5.6 (4,000 games) the timed effect is expected at -0.7 to +0.3,
  P(>0) 0.44-0.54. After 0 ±5.6, P(>0) is 0.22-0.29.
- **No enrichment seen:** true timed effects average -2.75 (sd 4.25) for 13 screened candidates and
  -0.25 (sd 3.5) for 68 unscreened. Since 26 Nov: -2.5 [-5.75, 0] and -1.0 [-2.75, +0.25]. Not a
  controlled comparison, but no sign that screening picks winners.
- **Same price per game:** in OpenBench games, 200k nodes took 65-70 s of thinking per pair and 10+0.1 took 63-66 s. A
  timed game costs no more, measures the thing we want and counts towards the SPRT. So a 200k screen
  can only tie with a timed screen of the same size if the two agree perfectly.
- The implied fixed/timed correlation is 0.37 with a 50% range of 0.08-0.64: poorly known.
- A 25k-node screen costs about 1/8. In simulation it pays from a correlation of about 0.35 (+3 to +18%
  there, +40 to +71% at 0.70, -6 to -19% at 0). Our eight pairs at 25-50k nodes show 4 of 8 signs
  agreeing, so it is unproven, not refuted.

Keep fixed nodes for splitting a net's quality from its speed, and for crash checks.

Caveats: 16 pairs, mixed node counts, time controls and hash; four fixed-node values are 128-game pilots;
`se-reuse-g60` and gen 14c are chained from two matches; the 50k-node SE grid (1,200 games a value) was
logged without intervals, so ±11 is taken from its game count.

## 2. Variance reduction

104,718 colour-swapped pairs from 68 tests (CI artifacts 5-21 Dec, OpenBench workers' PGNs).

- **Pairing already takes all of it.** Opening covariates (eval, side to move, material, queens, castling)
  explain 38% of the variance of a single game on held-out tests, and **-0.01% [-0.03, 0.00]** of a pair's.
  In a pair, an opening that favours one colour helps each engine once.
- **Past results on the same opening:** 1,906 openings occur in two tests. The correlation is
  +0.40 ±0.05 for the candidate's white game and **-0.00 ±0.05** for the pair score, so at most
  0.3% could be saved. The book is also too large for history: 96% of pairs are on an opening seen once.
- **Pentanomial scoring** needs 41% fewer games than treating games as independent. The queue already
  uses it. Any interval computed from W/D/L is about 1.3x too wide.
- **Openings:** information per pair is flat over |eval| 0.9 to 1.5+ (relative effect 0.87-1.05, each
  ±0.15-0.36). The best bucket weights, fitted on half the data, give x0.98 [0.92, 1.00] on the other
  half. The UHO book is already narrow; nothing to filter. The balanced 8moves book was not re-tested
  here (see the transfer audit in `docs/development.md`).
- **Shared openings between arms** (14 Dec screen, 1,000 openings, 5 arms): correlations of pair scores
  -0.01 to +0.06, so a common control arm saves nothing.

This meets plan.md's kill rule for the CUPED item (< 10% fewer games).

## 3. Factorial testing

- **The design matters more than the number of toggles.** Per pair, the variance of one toggle's effect
  is 1x an ordinary A/B for complement halves, 2x when both sides draw independently, and **4x** for a
  random half against plain main. In games per correct accept with six toggles: -65%, -40% and +2%.
- Each toggle has its own SPRT on its contrast; a decided toggle is fixed on or off for both sides and the
  others go on. The saving is below k-fold because the match lasts as long as its slowest toggle.
- **Errors:** false accepts for a toggle worth 0 are 4.2% (separate: 4.1%). Accepts that turn out not to be
  gains are 0.3-1.4% (separate 0.7-5.6%) for queue-like effects and interaction sd <= 1.
- **Interactions:** a pairwise interaction I adds I/2 to both effects and nothing else, so an effect means
  "averaged over the others on and off". Interactions of -1 Elo on average cost a few points of saving
  (k=6: 57% instead of 60%). They cannot be separated from the main effects inside this design, so
  toggles that touch the same mechanism must not share a match. The one past case we can read
  (`se-cheap-v1` + LMR base: +3.9 and +2.3 alone, -1.8 stacked) suggests about -8 ±6.
- The same savings hold for bounds [0, 5] (48 / 59 / 66%).
- **Practical form:** one binary, toggles as UCI options. Eight fixed rows (a Hadamard table; side B gets
  the opposite row) are balanced for up to seven toggles, so OpenBench can play it as eight ordinary
  tests with different option strings, given equal game counts.

Effects drawn uniformly from 0 to +5 give 55-75% at interaction sd <= 1 and mean 0; the "queue" prior is
N(-0.5, 3.5), close to the fit of our own timed results. The headline 49/59/65% use that prior with
interactions N(-0.5, 1), 4,000 simulated matches per arm. There is no real factorial match to check against: that is what the calibration is for.

**Calibration proposal:** four toggles with known results (for example two merged and two clear losers),
complement design, 14,000 games. That gives about ±3 Elo per toggle. Kill if an estimate falls outside
the combined interval of its SPRT result.

## Side observation: bounds

With ideas plentiful and games scarce, [0, 5] banks about 1.6x more Elo per game than [0, 3] under our prior
(6.9 ±0.4 against 4.4 ±0.2 per 100k games for N(-1, 3)), but about a third less per idea. [0, 3] is right only
while good ideas are the scarcer resource. Simulation only.

## Reproduce

```bash
python3 scripts/fewer_games.py transfer
python3 scripts/fewer_games.py funnel --reps 4000
python3 scripts/fewer_games.py factorial --reps 1200
python3 scripts/fewer_games.py extract --cand candidate --test NAME shard-*.zip > pairs.jsonl
python3 scripts/fewer_games.py openings pairs.jsonl
```

The adjudication replay, the shared-arm correlations and the STC-to-LTC line came from one-off scripts.
