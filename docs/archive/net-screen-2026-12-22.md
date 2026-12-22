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
