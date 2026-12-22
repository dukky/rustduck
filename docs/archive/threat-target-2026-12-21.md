# Threats as a training-only target: probe of the shipped net (21-22 Dec 2026)

Idea (section 4 of the [net review](net-review-2026-12-21.md)): threat inputs gave about +7 Elo at fixed nodes and
nothing in timed play. Train the ordinary net with a temporary extra head that predicts the en-prise mask from the
feature transformer's output, and delete that head at export.

## Plan and thresholds (written before any probe was run)

**Data.** `val-g19` (whole games in file order). Games are numbered from the file; even games = half A, odd games =
half B. Half A fits the probes (its last 10% of games choose the epoch). Half B is never used to fit a probe. For
the eval correction, half B is split again by game: fit on one part, score on the other, then swapped.

**Label.** The en-prise bit of the threat-input branches (attacked by a lower-value enemy piece, or attacked and not
defended), scored only for the non-king pieces on the board. "Is there a piece here" is known and is not scored.

**Line set** (blocked lines). Pieces that are not en prise through pawns, knights, kings or adjacent sliders, but
would be if every slider line at distance 2 or more were open. The label says whether the line is open, so
this set isolates "is something in the way".

**Probes.** Linear, and one hidden layer, on (a) the shipped net's head input (1,536 pairwise products), (b) raw
piece-square inputs. Base rate per piece and square. Learnability reference (c): a transformer of the shipped kind
(two views, pairwise products, one layer) trained from raw pieces on the mask itself.
Score: AUC, log loss, and R2 = 1 - log loss / base-rate log loss, on half B.

**Step 1 verdict** (best frozen-net probe F, learnability reference L):

| Verdict | Condition |
|---|---|
| Already known: drop | F has R2 >= 0.70 and line-set AUC >= 0.95 |
| Not representable: drop | L has R2 < 0.50, or L beats F by less than 0.05 R2 while F is below 0.70 |
| Learnable but missing: go on | L has R2 >= 0.60 and beats F by at least 0.10 |
| Anything else | Borderline: step 2 decides |

L is trained on about 0.5M positions, so it is a lower bound of what a full run can learn.

**Step 2 verdict.** A correction (rows added to the head's first layer, as the threat net has) is fitted on the
frozen net. A control gets the same rows for every piece present, without the mask. The idea survives if

1. the true mask lowers held-out loss beyond the control by at least 0.00003 (the seed gap), 95% interval above 0;
2. the mask predicted by L keeps at least half of that gain;
3. the mask predicted by F keeps clearly less than L's. If F's mask already gives the gain, the head can get it
   without a new target.

The trainer work (step 3) is done only if both steps pass.

### Refinement of step 2 (22 Dec 00:27 UTC, before the 40M-position predictor and the refits were scored)

- Fitting rows on half of half B is too noisy to use (0.26M positions for 24k-48k weights; early stopping at epoch 0-3,
  no arm moved). Two stronger tests replace it: (i) the full-size threat net itself (`threat-net-ci`), trained with the
  true mask, scored on half B with its mask replaced by predicted probabilities; (ii) rows on the frozen shipped net
  fitted on own-play training positions (D2022) and scored on half B.
- Half A (0.5M positions) limits the learnability reference, so it is also trained on training-pool positions (D2021,
  D2022; never on validation data). Results on half A alone are reported first.
- "Gain" in (i) is the threat net with the true mask against the matched control net (`control-net-ci`), so the 50% bar
  is applied to that difference. Seen so far: true mask -7.2e-5 +-1.9; predictor from 4M positions (R2 0.71) -1.9e-5
  +-1.7, i.e. 26%. The 40M-position predictor decides.
