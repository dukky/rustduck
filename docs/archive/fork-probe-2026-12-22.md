# Reduced quiets at a fork, 22 December 2026

## Rules fixed before the data

- *Sample:* reduced quiets at remaining depth 6-14 (depth 4-5 at a quarter of the rate), from one middlegame per UHO
  line, 500k nodes, Hash 32. Games with `g % 3 == 0` are held out.
- *Arms from the same state:* one ply less reduction, as is, one and two plies more, each with the normal re-search.
- *Confirmed reply:* the move beats alpha at full depth and again one ply deeper. An arm *misses* it when its final score
  is at or below alpha.
- *Price:* confirmed replies lost per million nodes saved (or won per million spent), bootstrap over games.
- *Calibration:* the rejected `lmr-all-late-8` (-15.9 Elo) and `cut-fail-1024` (-11.3) must cost more replies per node
  saved than a uniform extra ply (95% interval of the ratio above 1), directly or weighted by how often a flip reaches
  the root. Otherwise the measurement is blind to this kind of loss and is not used alone to nominate anything.
- *Signal:* chosen on development games only, tested once on held-out games against the uniform change of equal cost.
