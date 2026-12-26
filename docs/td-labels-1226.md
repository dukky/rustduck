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
