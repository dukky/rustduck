# Are our input buckets right? (1 January 2027)

Asked by the owner. Branch `input-buckets-0101`. Nothing is merged, queued or trained on the card.

## Rules, written at 13:00 UTC on 1 January before any result of this study

Known then: what our records say (section 3). Conversion used throughout: **1% of validation loss is about 25 Elo at equal nodes for changes of this kind** (kb16m to four bands: -0.35 to -0.48% and +6, +6, +6, +21; the
bands to `kb64-a`: -0.50% and +10 ±4; pawn pairs: -0.64% and +16), 1% of time is 1.1 Elo at 10+0.1 and 0.8 at 60+0.6.

**Merging.** Existing nets are projected onto coarser layouts: each new row is the mean of the rows it replaces, weighted by use. The loss this adds is an *upper* bound of what the finer blocks are worth, because a net trained that
way would make up for part of it. The same projection on a net without attack inputs (same recipe, size and layout) says whether attack inputs took over what buckets gave. Bar: the extra loss with attack inputs under half of that
without: the buckets are largely superseded. Above three quarters: they are not.

**Small nets.** Few positions reach each row, so small nets give a *lower* bound of what many blocks are worth. They are trusted only if, without attack inputs, they put `kb64-a` ahead of 16 king blocks as the 1/10-scale nets did (about
0.9% of loss); how much of that they show is the scale factor for the rest. A coin layout (`kb64-a` split by a coin that says nothing) measures what thinner data alone costs. Amounts of data: 50, 100 and 200 million positions.

**Time.** Engines of every layout that compute the same values (all blocks hold the same rows), so the tree is the same to the node.

**What decides:**
- *Fewer blocks:* recommended only if time saved less loss added, both in Elo and the loss scaled up as above, is at least +3; between 0 and +3 one arm at 1/10 scale on the card. Else keep.
- *More blocks:* an arm on the card only if a layout beats `kb64-a` by 0.3% at the largest small size, in both seeds, by more than the coin layout loses or gains, and its time is under 2%. The CUDA trainer stops at 64 blocks today, so
  nothing above 64 can go into tomorrow's net; it would be for the net after it.
- *Keep* if neither holds.
