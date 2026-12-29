# Which relations between pieces does the net miss? (29 December 2026)

Rules, written before any judged position of the full sample was looked at (only a 31,000-position pilot had been).

## Data
- Positions the search really asked the net about (evaluation neither in the hash entry nor known from before), from 10,800 games of our engine from UHO lines;
  one ply in eight searched with 60,000 nodes, one evaluation in 8,192 kept. Quiescence included. Positions in check are absent: the net is never asked there.
- Truth: PlentyChess 8.0.0 and Obsidian 16.0 as black boxes, 50,000 nodes each. Measuring only; no net of ours is trained on it.
- **Set aside: a quarter of the opening groups** (2,662 of 10,800 games). A group is all games whose book positions have the same pawns, so repeated lines and close relatives stay together.
  Positions that also occur in a development game are dropped from it.

## Method
- Target: truth minus the net's value in expected points, static and after quiescence, any recalibration by value and phase being free. Ridge regression over the relations of both sides.
- Judges' scales: fitted to game results on searched game positions of development games. The pilot used positions near the node's alpha bound (called the root score by mistake); both are reported.
- Development: five folds by opening group. Fold 0 picks each regularisation and is not counted.
- Second target: errors near the node's bound (within 60 cp), and the cost of values on the wrong side of it.
- **Then the shortlist is frozen (at most five families and one joint set, with their regularisation) and measured once on the set-aside games, for each judge apart.** Only those numbers count for the bars.
- Checks: attack inputs must come out at or near the top on the 1.1 net; a shuffled family must give nothing; a planted effect must be found.

## Bars
A family goes on if on the set-aside games it explains at least 3% of the new net's residual variance after quiescence beyond what the net has, or at least a third of what
attack inputs explain on the 1.1 net by the same method, at an estimated cost under 10% of speed. The pawn-and-king net: the same, with a 90% hit rate in a table that fits level 2 cache.
Known from the pilot: after quiescence the new net leaves only about 3% less error than 1.1 in all, so the first bar is as high as everything attack inputs brought.
