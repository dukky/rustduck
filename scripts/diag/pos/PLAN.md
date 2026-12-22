# Pilot: does training on positions the search evaluates close their error gap?

Written 22 Dec 15:55 UTC, before labelling at scale and before any net was trained on the new labels.

**Data.** One self-play file on `canada` (`canada-900001-2607000`, 5,000 nodes, 162,575 games, full FENs), split by game with a hash
(`split.py`): 10% **H** (scoring only), 45% **E** (extra positions and search roots), 45% **B** (base). Base training = B (7.07M) +
`barking-900001-2812000` (12.6M, other games of the same run). None of it is val-g13, val-g19, T80 March or leafset.
- *Search positions:* one random position per E game, searched for 200k nodes from a cleared engine (Hash 64); every 1,500th static
  evaluation (evaluation-cache miss) is taken, duplicates and checks dropped.
- *Label* (both extra sets and both held-out sets): fresh 5,000-node search by origin/main 4af85659, cleared tables, datagen's sign, unit and
  filter (no check, best move neither capture nor promotion, no mate score).
- *Ordinary extra positions:* random positions of the SAME E games, same count, relabelled the same way (their old labels are not used).
- *Check of the labels* on 2,907 datagen positions: rms fresh minus stored 0.039 in expected score (static eval minus stored: 0.073), mean
  difference 0.0006. Cp size 239 against 243. Base labels come from an engine a few days older; that is the same for all arms.

**Measured cost (canada, one thread):** 10.1 ms per label, 0.31 s per root; 59% of tried search positions survive the filter. So **24 ms per kept
search position** at 41 per root, 10.4 ms per kept ordinary one. 5M search positions = **33 core-hours**, not 12.

**Sizes.** ~2.8M search positions (72,881 roots, ~19 core-hours, GitHub agent job of 12 shards) and as many ordinary ones (~8 core-hours, canada).
Held out: 4,000 H games, ~160k search and ~160k ordinary positions.

**Nets.** CPU trainer, plain 768 -> 256 x 2 -> 8 buckets, mirror, lr 1e-3 -> 1e-5, batch 16384, 152M samples for every arm, seeds 1, 2, 3.
Target = the search score only (`--lambda 0`) in every arm: a search position has no game result of its own.
(a) base; (b) base + search positions; (c) base + ordinary extra positions. The extra file is listed twice in (b) and (c), so it is
~22% of the samples (each seen ~12 times).

**Score.** Squared error in expected score (sigmoid(cp/400)) against the held-out labels. Main set as in the probe: |label| < 600. Ordinary
error reweighted to the search set's phase x |score| cells. Gap = matched search error minus ordinary error for arm (c).
**Share closed = (search error of c - search error of b) / gap of c.** Intervals: bootstrap over games, seeds averaged; seed spread separate.

**Rule.**
- PASS: share closed >= 20% with the 95% lower bound above 10%, AND the loss of (b) on val-g19 is at most 0.5% above (c) (upper bound <= 1%).
- FAIL ("simply harder" or "costs elsewhere"): share closed < 10%, or val-g19 more than 1% worse.
- Between: inconclusive; say so.
- (c) against (a) is reported, not judged.
**Detectable:** with 4,000 games the paired difference should be known to ~1% of the search error; a 20% share is ~11% of it.

**Full architecture.** If (b) passes: continue the shipped H1536 net at a low rate with the CPU trainer on the same (b) and (c) mixes, as far as
canada's memory and time allow, and apply the same score. If that is too slow, it becomes the first step of any GPU arm.

**For the reviewer:** `src/poslabel.rs` (sign, unit, filter, clearing between labels, `tap` changes nothing in the search), `split.py`
(game boundaries), `score.py` (matching, bootstrap by game).

## Second stage, added 22 Dec 18:00 UTC (before any (b) or (c) net exists)

Lower search-position error is not yet shown to be worth Elo: L5 has 1.7% less of it than its control and plays level (-1.8 [-7.9, +4.3]).
So passing the error rule above only earns games. **Arm (b) plays arm (c)**, seed against seed (b1-c1, b2-c2, b3-c3, equal shares), 4,000 games
in all, 50,000 fixed nodes a move, UHO book, both colours per opening, one build per side of the same source, only the net differs.
- The large run is justified only if the pooled pentanomial 95% interval is wholly above 0 AND at least two of the three seed pairs are above 0.
- Otherwise the idea is parked, whatever the error says. No extension of the match.
- Control for the harness: b1 against itself, 400 games, must be 0 within its interval.
The small nets run in the engine with three constants changed (`H = 256`, `KING_LAYOUT = LAYOUT_NONE`, `HEAD = false`).

## Result, 22 Dec 19:40 UTC: FAIL (result.txt), so no games were played

Search error of (b) is 4.0% below (c); share of gap closed 10.0% [8.9, 11.0] (needed 20%). val-g19 is 3.5% [3.1, 3.8] worse (limit 0.5%),
ordinary held-out positions 5.9% worse. All three seeds agree. Not tested: the full H1536 net, where capacity may matter less.
That check was conditional on a pass here and was not run.
