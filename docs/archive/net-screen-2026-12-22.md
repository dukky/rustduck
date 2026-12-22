# Which measure should choose nets? (22 Dec 2026)

## Rules, written before any candidate measure was computed

- **Data.** Every pair of our own nets with both files and fixed-node games (100k or 200k nodes). Timed results are left out: they mix
  in speed. The threat nets have recorded losses only. No threat, depth-9 or stopped-net pair enters the candidate test.
- **Model.** Elo of a pair = slope x (difference in the measure) + (own quirk of net A) - (own quirk of net B) + game noise.
  Pairs that share a net share its quirk. The measure's own sampling error (blocks of consecutive positions) is added on the other side.
- **Split.** *Choosing* pairs: everything trained before 12 Dec (H1024: ablation, block and generation series).
  *Judging* pairs: the 1/30 and 1/10 series of 15-22 Dec (H1536). Slopes and the choice of a candidate come from the first set alone.
- **Test.** The candidate with the best likelihood on the choosing pairs, and only that one, is compared with val-g19 loss on the
  judging pairs. It replaces loss if its log-likelihood there is at least 2 higher. All others are reported as description.
  A permutation of the candidate's values over the choosing pairs says how good the best of this many candidates looks by luck.
- Games stopped early by a sequential test overstate the difference; the fit is repeated without matches under 1,000 games.

## Answer

**Loss is a good predictor when two nets learn the same thing from the same data, and a poor one when the data or the target changed.**
Today's two layouts are the good case. Loss predicted about +4.5 for each; the games gave -1.8 +-6.1 and +6.1 +-6.2. Both fit
(1.2 and 0.3 standard errors off). We were reading noise, on both sides: val-g19 itself is uncertain by +-0.00003 for such a pair.

| pairs | Elo per 0.00001 less val-g19 loss | one net's quirk (sd) | so a pair scatters by (sd) |
|---|---|---|---|
| same data and target: shape, length, seed, amount of data (37) | **+0.78 [0.67, 0.92]** | 2.7 [0.7, 4.8] | 3.8 Elo |
| of those, differences under 0.00015 (29) | +0.92 [0.62, 1.24] | 1.7 [0.0, 3.9] | 2.4 |
| changed data mix, result weight, position filter or teacher (27) | +0.24 [0.15, 0.34] | 5.1 [2.7, 9.0] | 7.2 |
| all 64 | +0.42 [0.33, 0.53] | 7.4 [5.4, 10.0] | 10.5 |

The split into the first two kinds was made after seeing the raw differences, not before; it follows the old finding that recipe questions
mislead. Interval of the slope and quirk: profile likelihood. In the first group noise alone does not quite explain the scatter
(chi-squared 65 on 36), but four matches cause most of it (fC, s4-s2, len15, arm5), and fC and arm5 were stopped early on a win.

- **A 0.00003 gain is worth +2.3 Elo [2.0, 2.8]** in expectation for a shape change, with a pair scatter of 3.8: a 72% chance that the net is
  better at all. For a data or target change it is worth +0.7 and the chance is 54%.
- **The pass line equals the ruler's own error.** 95% error of a val-g19 difference (same positions, 100 blocks): +-0.000034 for `l5-s1`, +-0.000027
  for `q4-s1`. T80 March (2M positions) has +-0.00002. The mean of the two sets has +-0.00002, and predicts
  shape changes slightly better (quirk 2.2 against 2.7, a difference this table cannot prove; I added this mean after seeing the raw losses).
- **A loss reading of a shape change is worth about 2,400 games** (from 800 to over 10,000 given the interval of the quirk); of a data change, about 750.
- Different seeds of one recipe (4 pairs) show no quirk of their own: chi-squared 2.1 on 4.
- Outside the fit: the threat net against its control, 0.000072 less loss, predicted +5.6, got +7.2 [2.0, 12.5] (OpenBench 18). Finer output layer:
  predicted +3.3, got +1.5 [-3.1, +6.1], timed.

## Candidates

22 measures on the same nets: loss on three sets, raw and at each net's best scale; score or result alone; by phase; weighted to level positions; weighted
to the material and score mix of our match games (UHO book, 28,900 positions from new games); on those games; and against deeper searches of main
on 3,588 new positions: order of the quiet moves (98,776 children, 4,000 nodes each), regret and misses of the best move of a 300,000-node search,
jumps of the evaluation two plies apart along the best line, and distance from the deep score there. Agreement of small fixed-node *searches* was not tested.

- **By the rule, middlegame loss (13-23 pieces) won**: best on the 41 choosing pairs, then +3.97 log-likelihood over val-g19 loss on the
  23 judging pairs (needed +2). **I do not recommend switching to it.** Its lead comes from the three data-mix arms (-1.3 without them), and on the 37 shape pairs it is
  clearly worse than plain loss (log-likelihood -96.3 against -89.3). For changed data it is the best single measure (-78.8 against -82.3), so it is worth printing there.
- Loss weighted towards level positions, 4p(1-p), did better than plain loss on the judging pairs and was no worse in either group. It was not the one chosen, so this is a
  hypothesis for the next nets, not a result.
- T80 March alone: as good as val-g19 for shapes, useless for changed data (+0.07 [-0.03, 0.17]).
- Move order, best-move agreement and line stability all predict worse than loss: weighted correlation with Elo on the shape pairs 0.33-0.67 against 0.89, and about 0 on changed data. They are also
  noisier here; a much larger set could look better, but not by enough to expect a win.
- With 23 judging pairs, several sharing a control, only strong effects can show. A measure slightly better than loss would be missed.

## Which rule from now on

1. **Shape, length, amount of data:** use the mean of val-g19 and T80 March. Drop the arm if it is not at least 0.00002 better than the control (the 95% error of that mean;
   expected gain about +1.7). Do not require 0.00003 on one set.
2. **Changed data mix, lambda, filter, teacher:** loss only discards disasters (0.0003 worse); games choose.
3. **Games choose among survivors, at 100k fixed nodes: 10,000 per arm**, stopped at 4,000 if the estimate is below 0. If a second seed is trained anyway, 5,000 each.
4. Fixed nodes hide speed, so a timed match still decides a merge.

Games for a true +5 at one-sided 5%, with 197 Elo of noise per game (tests 61 and 62):

| games | 95% half-width | chance to show +5 | OpenBench hours at 2,800 games/h |
|---|---|---|---|
| 2,000 | 8.6 | 30% | 0.7 |
| 4,000 | 6.1 | 48% | 1.4 |
| 6,000 | 5.0 | 63% | 2.1 |
| **10,000** | **3.9** | **81%** | **3.6** |
| 16,000 | 3.1 | 94% | 5.7 |

2,800 an hour is what the fleet did on tests 61 and 62 this afternoon. Two GPU hours against 3.6 hours of a different machine is a fair match; 4,000 games are too few to overrule a loss gain.
For `kb64-l5` and `kb16m-q4`: loss and games together give +0.5 +-4.8 and +5.5 +-4.8 (95%). Both stay alive; queen routing leads.

## What limits this

- Sequential stopping inflates some old results; without matches under 1,000 games the shape slope is +0.74 [0.62, 0.87], nearly the same.
- Every net here is scored on a set made by our own nets of the time; `val-g19` favours nets like the H1536 of 16 December.
- `mix` in the 19 December data screen is `h1536-s1`. Fine-tunes of November (lambda probes) and the recipe-length nets have no games or no file, and are left out.

## Reproduce

`tools/net-screen/dump.rs` (net outputs), `makeref.py` (reference positions), `metrics.rs`, then `scripts/net_screen.py metrics.tsv`. The metrics, the list of nets and the reference
positions are kept outside the repository (`net-screen-1222` in the data folder).

## All pairs

Loss differences in units of 0.00001 (negative = better), +-95%; fixed nodes: 200k, the last two 100k.

| net | against | series | games | g19.loss | g13.loss | t80.loss | Elo |
|---|---|---|---|---|---|---|---|
| ctlB | ctlA | ablation | 4992 | -4.7 +-6.2 | -5.6 +-6.3 | -2.4 +-4.0 | -0.1 +-5.4 |
| arm0 | ctlA | ablation | 384 | +38.5 +-6.8 | +40.2 +-8.1 | +36.4 +-4.0 | -47.3 +-20.8 |
| arm1 | ctlA | ablation | 2688 | +1.0 +-6.2 | -1.3 +-4.8 | -4.1 +-3.6 | -5.6 +-7.3 |
| arm2 | ctlA | ablation | 2688 | -36.3 +-6.8 | -17.1 +-7.9 | +4.3 +-4.2 | -5.2 +-7.5 |
| arm3 | ctlA | ablation | 2688 | +1.4 +-1.5 | +1.9 +-1.8 | +4.6 +-1.1 | -6.0 +-7.2 |
| arm5 | ctlA | ablation | 1152 | -6.9 +-2.3 | -5.2 +-2.6 | -7.6 +-1.4 | +16.9 +-11.3 |
| arm8 | ctlA | ablation | 2688 | -28.6 +-7.2 | -23.3 +-7.4 | -5.1 +-4.1 | +6.7 +-7.4 |
| kb16 | ctlA | ablation | 12740 | -9.4 +-2.9 | -8.0 +-3.2 | -10.0 +-1.5 | +5.8 +-3.3 |
| l1w | ctlA | ablation | 1048 | -9.0 +-6.1 | -10.5 +-5.9 | -10.7 +-4.0 | +15.9 +-11.9 |
| B | A | block | 400 | +53.7 +-7.9 | +48.5 +-8.4 | +47.2 +-4.4 | -39.5 +-22.8 |
| H | A | block | 428 | -30.8 +-6.4 | -22.4 +-8.0 | -22.6 +-3.6 | +31.8 +-18.3 |
| S0 | A | block | 1200 | +0.4 +-7.1 | +3.5 +-8.4 | +4.9 +-3.6 | +2.9 +-10.9 |
| R1 | A | block | 1200 | +0.4 +-5.8 | +3.1 +-6.9 | +5.2 +-3.4 | +0.0 +-11.0 |
| R2 | A | block | 1200 | -9.1 +-5.7 | -6.8 +-5.8 | -5.1 +-3.0 | +3.2 +-11.0 |
| R3 | A | block | 1200 | +2.5 +-2.8 | +1.8 +-3.5 | +3.9 +-1.9 | +4.3 +-10.6 |
| R4 | A | block | 1200 | -2.6 +-1.6 | -2.3 +-1.8 | -2.0 +-0.9 | +5.8 +-10.8 |
| R5 | A | block | 1200 | -1.2 +-5.8 | -1.6 +-6.9 | +1.3 +-3.6 | +4.6 +-11.2 |
| W2 | A | block | 450 | -27.3 +-4.3 | -7.8 +-4.4 | -6.6 +-1.6 | +22.1 +-16.9 |
| W4 | A | block | 650 | -32.2 +-7.3 | +6.3 +-7.9 | -5.2 +-2.6 | +17.1 +-13.6 |
| LS | A | block | 800 | +50.3 +-4.3 | +33.5 +-4.7 | +12.8 +-1.7 | -1.3 +-12.9 |
| LR | A | block | 350 | -21.1 +-4.7 | -1.0 +-5.1 | +2.3 +-1.8 | -10.9 +-18.0 |
| W1 | A | block | 1200 | -13.8 +-3.1 | -5.0 +-3.7 | -5.4 +-1.6 | +6.1 +-11.1 |
| W3 | A | block | 1200 | -30.8 +-6.0 | -1.7 +-6.8 | -8.0 +-2.4 | +1.5 +-10.8 |
| W6 | A | block | 200 | -30.4 +-7.9 | +12.8 +-9.1 | -4.2 +-3.0 | +47.8 +-27.6 |
| W2s2 | A | block | 1150 | -28.6 +-4.7 | -5.0 +-5.1 | -9.7 +-2.1 | +14.2 +-11.4 |
| A2 | A | block | 1200 | -2.8 +-2.5 | +1.0 +-3.0 | -2.9 +-1.6 | +6.7 +-10.4 |
| T3 | ctl13 | t80 | 474 | -31.0 +-5.2 | -0.5 +-5.6 | -115.6 +-4.0 | +28.7 +-17.0 |
| T2 | ctl13 | t80 | 500 | +34.1 +-17.8 | +182.4 +-24.2 | -177.8 +-9.2 | -12.5 +-18.3 |
| T3w | T3 | t80 | 1202 | -3.7 +-2.8 | +7.4 +-3.4 | -23.0 +-1.7 | +1.2 +-10.6 |
| fA | g13 | full | 2798 | -22.3 +-5.2 | +1.4 +-6.3 | -99.9 +-4.2 | +9.1 +-7.3 |
| fC | fA | full | 252 | -15.4 +-3.1 | -8.8 +-3.3 | -15.2 +-2.0 | +45.8 +-22.8 |
| fB | fA | full | 2254 | -9.9 +-2.3 | -5.6 +-2.5 | -7.5 +-1.3 | +9.9 +-7.9 |
| g15 | fC | full | 2500 | -14.0 +-4.7 | +3.3 +-5.4 | -45.4 +-2.6 | +9.3 +-7.4 |
| gD | fC | full | 9100 | -7.5 +-3.6 | +10.4 +-4.2 | -37.3 +-2.2 | +5.3 +-3.9 |
| g16 | g15 | full | 1100 | -1.1 +-2.7 | +5.9 +-2.5 | -9.1 +-1.7 | -5.4 +-11.6 |
| g17 | g15 | full | 1700 | -26.3 +-4.3 | -3.4 +-4.1 | -4.5 +-1.8 | +11.0 +-8.8 |
| g18 | g15 | full | 1190 | -28.8 +-7.0 | +11.9 +-6.8 | -3.5 +-2.6 | +14.3 +-11.0 |
| g19 | g15 | full | 1830 | -24.8 +-4.6 | -1.4 +-4.3 | -4.9 +-2.0 | +11.2 +-8.9 |
| g20 | g15 | full | 1020 | -38.2 +-4.8 | +0.0 +-4.3 | -3.5 +-1.9 | -4.8 +-11.3 |
| W2 | g15 | full | 300 | +16.4 +-8.5 | +34.5 +-8.7 | +29.6 +-3.6 | -46.0 +-23.3 |
| Sdistill | Sraw | full | 900 | -18.7 +-7.4 | -16.2 +-8.7 | +6.7 +-4.1 | -8.2 +-12.9 |
| h1536-s1 | h1024-s1 | 1/30 | 2000 | -29.5 +-6.3 | -22.6 +-8.2 | -25.0 +-3.7 | +32.9 +-8.7 |
| h1536-s1 | h1536-s2 | 1/30 | 2000 | +3.0 +-2.9 | -0.8 +-3.0 | -1.9 +-1.6 | -4.0 +-8.0 |
| e4-s1 | h1536-s1 | 1/30 | 2000 | -8.8 +-2.9 | -5.9 +-3.4 | -9.4 +-2.3 | +6.6 +-8.5 |
| e4-s2 | h1536-s2 | 1/30 | 2000 | -7.8 +-2.7 | -6.9 +-3.8 | -10.7 +-1.9 | +6.1 +-8.4 |
| e2-s1 | h1536-s1 | 1/30 | 2000 | -5.1 +-2.1 | -3.6 +-2.6 | -5.6 +-1.6 | +6.6 +-8.4 |
| e2-s2 | h1536-s2 | 1/30 | 2000 | -2.4 +-2.1 | -2.4 +-2.9 | -5.2 +-1.4 | +6.8 +-8.2 |
| kb32-s1 | h1536-s1 | 1/30 | 2000 | -0.3 +-1.3 | -1.4 +-1.4 | -2.1 +-1.0 | +3.1 +-8.3 |
| kb32-s2 | h1536-s2 | 1/30 | 2000 | -0.6 +-1.4 | -2.1 +-1.6 | -2.6 +-1.0 | -3.7 +-8.2 |
| s4-s1 | h1536-s1 | 1/30 | 2000 | -9.7 +-3.3 | -7.4 +-4.0 | -13.3 +-2.3 | +6.4 +-8.3 |
| s4-s2 | h1536-s2 | 1/30 | 2000 | -8.8 +-3.4 | -7.6 +-3.9 | -15.3 +-2.1 | +20.9 +-8.3 |
| s4-s1 | e4-s1 | 1/30 | 2000 | -0.9 +-3.1 | -1.5 +-4.0 | -3.9 +-2.0 | +3.1 +-8.5 |
| s4-s2 | e4-s2 | 1/30 | 2000 | -1.0 +-3.3 | -0.7 +-4.1 | -4.6 +-2.2 | +3.8 +-8.7 |
| t80only | h1536-s1 | 1/30 | 2000 | +118.6 +-9.7 | +192.4 +-16.9 | -19.1 +-2.9 | -27.7 +-8.6 |
| ownonly | h1536-s1 | 1/30 | 2000 | +14.5 +-7.1 | -28.2 +-7.2 | +149.1 +-5.1 | -15.0 +-8.7 |
| mixg15 | h1536-s1 | 1/30 | 2000 | -22.2 +-4.0 | -2.2 +-2.7 | +1.7 +-1.5 | -5.6 +-8.1 |
| schB | schA | 1/30 | 2000 | +14.1 +-2.0 | +15.3 +-2.2 | +11.1 +-1.3 | -4.2 +-8.1 |
| schC | schB | 1/30 | 2000 | -51.6 +-5.0 | -56.4 +-5.1 | -45.9 +-2.9 | +30.8 +-8.3 |
| schD | schA | 1/30 | 2000 | -39.2 +-4.3 | -42.6 +-4.2 | -34.0 +-2.5 | +27.7 +-8.4 |
| ws0 | l05 | 1/10 | 2002 | +33.8 +-6.9 | -6.1 +-7.8 | +5.4 +-2.6 | -13.4 +-8.2 |
| len15 | l05 | 1/10 | 2002 | -9.4 +-2.5 | -5.9 +-2.6 | -9.2 +-1.4 | +18.1 +-8.2 |
| sub102 | l05 | 1/10 | 2000 | +37.2 +-4.3 | +35.3 +-4.9 | +33.8 +-2.7 | -19.5 +-8.3 |
| l5-s1 | ctl-s1 | 1/10 | 4000 | -5.7 +-3.4 | -5.0 +-3.8 | -0.9 +-2.1 | -1.8 +-6.1 |
| q4-s1 | ctl-s1 | 1/10 | 4006 | -5.7 +-2.7 | -3.5 +-3.3 | -4.0 +-2.0 | +6.1 +-6.2 |
