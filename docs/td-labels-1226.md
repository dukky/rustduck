# Labels that look a few moves ahead (26 Dec 2026)

Today's label of a position: half its own search score (as a win probability), half the game result. Tested here: part of it becomes a decaying
blend of the search scores of the next positions of the same game (TD(lambda) style).

## Offline check: rule, written before anything was computed

`p` = sigmoid(score / 400), `r` = result, both from White's side. `G` = blend of the later kept positions' `p`, weight d^k for the k-th next one; either
scores only (weights add to 1 over what is left of the game), or running into the result at the game's end.
`D` = a search of 1,000,000 nodes by today's main engine, on the same scale as `p` (both scales fitted to results).

- Own (seeds of November) and Lc0 2024 positions are judged separately. Half of the games choose the setting, the other half give the number; intervals over games.
- **Main number:** squared error against `D` of the score half, `(1-b) p + b G`, compared with `p` alone. The result half stays as it is.
- **No net test** unless the chosen setting lowers that error by at least 5% on both kinds of data with the interval below 0, and is not more than 2%
  worse in any of: drawn games, decided games, scores within 100, scores beyond 400.
- Better prediction of the game result is reported but cannot pass by itself: `G` knows later moves, so it must predict the result better.
- **Known answer.** The error of the *whole* label against `D` will favour less result (lambda 0.1), and lambda 0.1 lost 26.6 Elo at full scale. So the whole label's
  error decides nothing, and replacing part of the *result* half is judged only beside the score half, never on this number alone.
- What the check cannot see: much of a label's noise averages out over billions of positions, so a smaller error may be noise that training removes anyway.

## Result: no net test

**Where whole games exist.** 84.9% of the training pool is still in game order and can be relabelled while it is read: own files other than pool8 (27.7%) and Lc0 2024 (57.2%).
pool8 (15.1%) was shuffled position by position; its order is gone. The packed format has no game marks, but in 3.9M sampled neighbours a new game always shows
as a different result, more pieces or more than 16 changed squares (doubtful pairs: about 600 per million in Lc0, next to none in own data). Scores and results are stored from White's side, so no signs turn.

**Check** (12,000 searches of 1M nodes, one position per game; 11,822 used). Chosen on the first half: scores only, d = 0.7, b = 1/4. Change of squared error against the deep search, second half:

| | own | Lc0 2024 |
|---|---|---|
| all | **-7.5% [-9.6, -5.1]** | **+2.3% [-0.5, +5.4]** |
| drawn games | -6.2 [-8.5, -3.7] | -0.3 [-3.0, +2.5] |
| decided games | -8.5 [-12.2, -4.8] | +4.3 [-0.3, +9.8] |
| scores within 100 | -13.6 [-20.5, -5.9] | +10.6 [+5.0, +18.9] |
| scores beyond 400 | -6.3 [-8.9, -3.3] | -3.3 [-6.5, +0.3] |
| error of the own score (rmse) | 0.065 | 0.040 |
| log loss against the result | -1.4% | -1.1% |

- **The rule needed -5% on both. Own data pass, Lc0 fails**, and fails the "not 2% worse" condition as well. Lc0 is two thirds of what could be relabelled.
- No setting gets there: the best of 20 blends at 8 strengths removes 2.2% on Lc0 in the half it was chosen on. Slow decays (d of 0.9 and more) are worse on both at b of 1/2 and more.
- The deep search's scale is itself fitted. With it multiplied by 0.6, 0.8, 1.2 and 1.5, re-choosing the setting each time, Lc0 stays between +0.2 and +0.6%; own data range from -0.4 to -8.3%. So the failure on Lc0 is firm, the size of the gain on own data is not.
- Known answer: the whole label's error falls from 205 to 45 (own) and 194 to 23 (Lc0, x 1e-4) with lambda 0.1, the setting that lost 26.6 Elo. That number is misleading, as expected. The blend in place of half of the *result* half lowers it too (to 80 and 66), for the same reason, and is no evidence.
- Not independent: today's engine, the judge, learned from these same sources.

**Own data only** (looked at after the result, so a hint): 27.7% of the pool with a slightly better score half. No net was trained; whether 4,000 games could see it is a guess, and the guess is no.

**Trainer option.** `--ahead-blend b --ahead-decay d --ahead-end scores|result` (`tools/nnue-trainer/src/ahead.rs`) relabels while reading: no copies on disk, same positions in the same order.
Unit tests pass. Not done, because there is no net test: the byte comparison with the option off, the CUDA build and the reading speed.
