# Reports of studies without a write-up of their own, night of 28 to 29 December 2026

The final reports as the agents sent them; only paths of the machines are shortened. Bars were fixed before the results where a report says so; the code is on the branch named with each.

## Search statistics and the net's inner numbers

Branch `learned-search-1228`.

**Both studies are closed. There is no step 2, and nothing is worth running until 04:30.** The net's inner numbers and the search's own statistics do carry information. Almost all of it is "a capture is hanging", which quiescence and the hash entry already say. Beyond those two, everything is far below the 5-point bar.

**The literal bars were passed on the static error, but for the wrong reason:**
- Inner numbers against the existing signals: +15.8 points.
- Search statistics against the refitted correction: +20.4 points.
- Four plain capture flags and counts alone gave +19.3, so I closed on the reviewer's stricter comparison.

**Data:** held-out opening lines, fresh depth-10 look, 95% intervals by line. The decisive table has 39,340 nodes from 891 lines.

**Gain in explained variance beyond quiescence + hash entry + captures (points)**

| Target | Base | Inner numbers | Search statistics | Two nets' difference |
|---|---|---|---|---|
| Signed error | 69.7% | +1.3 [1.1, 1.5] | +0.5 [0.3, 0.7] | +1.2 [0.9, 1.5] |
| Error above +100 | 58.2% | +1.4 [1.1, 1.6] | +0.7 [0.4, 0.9] | +1.0 [0.7, 1.3] |
| Error below −100 | 36.6% | +1.7 [1.0, 2.5] | +0.2 [−0.5, 0.9] | +2.5 [1.8, 3.2] |
| Change, depth 4 to 10 | 16.3% | +2.2 [1.8, 2.6] | +0.8 [0.4, 1.1] | +0.5 [0.3, 0.7] |

- **Controls:** the other-position control for the two nets gave about 0. Shuffled inner numbers gave −0.4 to +0.2 in the other fits.
- **Best case for the inner numbers:** quiet nodes only, +3.0 [2.1, 3.8].

**Step 1, moves**

| Target | Existing signals | With inner numbers |
|---|---|---|
| Miss of 50+ by a reduced quiet, caught at 5% extra nodes | 28.8% | 32.3%, +3.6 [0.5, 6.0]; bar +10 |
| Same, two plies deeper | 31.0% | −0.3 [−3.4, 3.3] |
| Table move is singular | 13.0% | +2.0 [1.7, 2.2]; today's half-depth check gives +64 |

- The miss rows rest on 922 big misses.
- The two nets' difference caught +1.9 [−1.0, 4.6], the same as its control (+2.1). So I did not pursue forecasting the disagreement.

**Step 1b, search statistics**
- **By age of the search:** the gain grows, as the idea predicts, but stays tiny. It is +0.2 at 5-20k nodes, +0.5 at 20-100k, +0.6 at 100-300k and +1.0 [0.6, 1.2] at 300k-1M. These are beyond the same tables taken from another search.
- **By node depth:** +0.4 to +0.8 everywhere.

**The −57% of today's correction is an artefact of my formula, not a fault.** Unit and sign are right: the slope of error on correction is 1.19, and 1.32 on quiet nodes. Sampled nodes have a mean error of +139 cp, because the side to move can often win something. That offset was charged to the correction. On quiet nodes it explains 11% as applied, or 15% with the offset removed.

**Already tried:** hidden activations were used before. On 21-22 December a linear read-out of the head scaled margins by expected error size: −0.3 [−6.8, +6.1] Elo. This study adds signed errors, moves, singularity and search statistics.

**Limits:**
- Offline only, no search was changed.
- One fitting method: boosted trees over linear and small-net read-outs.
- The 1,024-wide net was used only for the disagreement; its inner numbers were not tested.
- Move and singular samples were cut to about 46,000 and 50,000 to meet midnight.

**Largest honest version (not recommended now)**
- **Output:** about four numbers per node from the first layer: value shift, reduction shift, reverse-futility margin shift, singular margin shift. All start at zero.
- **Cost on a CPU:** under 100 multiply-adds a node by my estimate, not measured.
- **Training:** by game results, not labels. Perturb the weights, play, update.
- **Budget:** at your calculated 140,000 games an hour for 50 cents, one hour resolves about ±1.3 Elo for one comparison (my estimate). Several hundred weights would need tens of hours, and the GPU player is itself unproven.
- **First kill point:** 32 weights against 32 tuned hand signals with equal compute, judged by the move-quality test.
- **My odds:** about 3% for something large, 10% for a few Elo.

**Alternatives of the same size** (I read only abstracts and search excerpts)
1. **Adapt the evaluation during the search.** [Online fine-tuning](https://arxiv.org/abs/2311.07178) cut solving time to 23.5% in 7x7 Killall-Go. Step 1b and the earlier −10 speak against it here: 2%.
2. **Learn the whole search end to end.** [MCTSnets](https://proceedings.mlr.press/v80/guez18a.html) did this for Sokoban. It fits our MCTS engine better than alpha-beta: 3-5%.

Automatic tuning of selective search is old ([genetic algorithms in chess](https://arxiv.org/abs/1009.0550)), so none of this should be called new.

**Next:** I would spend nothing more on read-outs of the current net. About 30% of the static error stays unexplained even with quiescence and the hash entry, and none of these signals reaches it. That points to better nets.

**State**
- warsaw's `ob-worker` is running again.
- Self-play there is still stopped. Remove `~/selfplay11/s900201/STOP` and restart `collect.sh` if you want it back.
- Branch `learned-search-1228`, commit 7c00d783, is local and not pushed. It holds the logging code and scripts; bench is 146525, as main.
- Result files are in warsaw `~/learnsearch1228/res`. I deleted the threat net's copy there.
- plan.md is not updated.

## Briefing by a large net, and moves that are hard to answer

Branch `briefing-1228`.

**Both ideas are closed: neither reaches its bar.** Samples were cut to meet the 00:00 deadline. madrid's ob-worker is running again, nothing of mine runs on the desktop, and nuremberg is marked RELEASED (I never used it).

#### A. The briefing: CLOSED
181 roots (one per opening line, all phases), 1M-node search each, 523k sampled positions labelled at 20k nodes. Figures are % of squared raw static error removed beyond the control (correction history + one global briefing), fitted on half of each root's third-move subtrees and tested on the other half.

| Perfect briefing | All nodes | Quiet nodes only |
|---|---|---|
| Piece-square numbers | +1.0 [+0.8, +1.3] | +1.3 [+0.9, +1.7] |
| Net's last layers | +1.0 [+0.7, +1.3] | +1.2 [+0.8, +1.6] |
| **Everything together (bar: +10)** | **+2.1 [+1.7, +2.5]** | **+2.1 [+1.4, +2.7]** |
| Same, split by first move | +0.9 [+0.5, +1.2] | +0.8 [+0.5, +1.2] |
| Flattering: random split | +4.5 [+4.0, +4.9] | +4.7 [+4.1, +5.4] |

- **Staleness:** 3 to 4% within 8 plies of the root, 0.3% beyond ply 17, nothing after five men are gone.
- **Controls:** another root's briefing, and one chosen by material and kings, gave 0.0 (first scoring only). Correction history alone removes 3.9% (all nodes) and 7.7% (quiet).
- **Must say no / must find:** random signs gave 0.0; a planted effect worth 13.5 was found at 12.4 (both on quiet nodes; the all-nodes repeat was stopped at the deadline).
- **More data helps a little:** fitting on 7/8 instead of half raised the quiet figure from 1.2 to 1.8 (first scoring).
- **Scoring was corrected after seeing results.** The first version clipped errors after the correction. A second version showed +11.0 on all nodes, but that was an artefact: a second *global* pass also "gained" 6.8 there. The table clips once, before any control.
- The search test (step 4) was not run, because the bar failed. Search settings as part of a briefing were not tested.

#### B. Hard to answer: CLOSED at 100k nodes
1,675 positions, one per line. Two or more moves lie within 5 / 10 / 20 cp in 17 / 27 / 42% of them; 710 had moves to compare. Figures are hundredths of a point per move of a game, 10 cp margin, net of what the choice gives up.

| Opponent | Forecast's net gain | Ceiling: its answer nearly known |
|---|---|---|
| Ours, 5k nodes | +0.071 [+0.017, +0.127] | +0.237 [+0.167, +0.312] |
| Ours, 25k | +0.052 [+0.013, +0.094] | +0.150 [+0.102, +0.206] |
| **Ours, 100k (bar: +0.10)** | **+0.012 [−0.013, +0.040]** | +0.084 [+0.045, +0.126] |
| Release 1.0, 25k | −0.007 [−0.050, +0.041] | +0.189 [+0.121, +0.264] |
| **Release 1.0, 100k** | **−0.016 [−0.042, +0.012]** | +0.141 [+0.097, +0.195] |

- **The effect is real.** Moves differ in how much the answer loses by about 1.4 points per 100 (sd) at 100k nodes, and split halves agree at +0.83.
- **It cannot be forecast well enough.** Within a position, the forecast's correlation with the loss is +0.16 against ourselves at 100k and +0.04 against 1.0.
- **It is mostly our own reflection.** What works against our quick self does nothing against 1.0 at the same 25k nodes.
- A 20 cp margin changes little for the forecast.
- **Controls:** the shuffled forecast never gained; a planted effect was found.
- **One arm looked better:** using our own damped 25k trial answers at 20 cp gained +0.137 [+0.031, +0.259] per *choice position* against ourselves at 100k. That is about 0.06 per move, still under the bar, not clear against 1.0, and one of many arms.
- **Short of time (crude):** a 5k or 25k opponent stands in for one low on time. Even there the gain is below 0.10, and large clock gaps are rare in our data (median 7.6% at ply 30).

#### Ceiling to real version
- **A:** a net sees only the root, while this briefing was fitted on hundreds of deep values from the tree itself. It would get a fraction of 2%, minus 0.1 s a move.
- **B:** the forecast used a 1M-node search after each candidate, far more than the opponent spent. A real version would have much weaker signals.
- **Shared weakness:** all judging is by our own engine.

#### Overlaps and prior work
- **In our records:** A overlaps with learning from the own search (−10 Elo) and the root policy net. B is close to plan.md's "complication bias" and opponent-modelling notes, which `tried.py` shows no test of.
- **A, published:** [Dyna-2](https://icml.cc/imls/conferences/2008/papers/564.pdf) and [temporal-difference search](https://webdocs.cs.ualberta.ca/~mmueller/ps/2012/2012-Silver-Temporal-difference-search.pdf) learn a temporary evaluation for the current position in Go. I did not find a large net briefing a small one, in few searches.
- **B, published:** [opponent-model search](https://content.iospress.com/articles/icga-journal/icg16-4-03), [speculative play](https://apps.dtic.mil/sti/html/tr/ADA259234/index.html), [fallible endgame play](https://centaur.reading.ac.uk/4550/1/2003a_ICGA_J_H_Reference_Fallible_Endgame_Play.pdf). I read search summaries, not the full papers.

#### Next
- Build neither. Reopen B only for a known, much weaker opponent, using its real games.
- **Worth a look:** one *global* linear read-out of the net's own inner layers, side to move and piece placement removed 34% of the remaining squared error on quiet nodes, on held-out roots. Part of that may come from how searched positions are selected. A cheap test is whether it holds on ordinary game positions; if so, it is a training question for the main net.

Code: local branch `briefing-1228` (6514f6a3, not pushed), folder `tools/briefing1228`. `anaA5.py` and `anaB.py` hold the final scoring.

## Memory of similar positions

Branch `similar-memory-1228`.

**CLOSED. A memory of other games' positions explains about 1% of the net's error, at most 0.7 points more than a regression without memory. The bar was 5.**

**Setup:** 32,382 query positions from 10,799 games (`val-g19`). The target is stored 5,000-node score minus current net value, in win probability, with the average bias per engine version removed. Search was exact nearest-neighbour. Memory up to about 138M comes from the queries' engine generation; beyond that it is older labels. I stopped at 379M for the midnight deadline.

**Error variance explained, % (95% intervals by game: about ±0.3-0.4 from 100M, narrower for small values)**

| Key | 100k | 1.2M | 10M | 100M | 379M | Regression, same key |
|---|---|---|---|---|---|---|
| First layer (16 numbers) | 0.1 | 0.3 | 0.4 | 0.9 | 0.8 | 0.6 |
| Second layer (32) | 0.1 | 0.1 | 0.5 | 0.6 | 0.5 | 0.5 |
| Random projection of the first-layer input | 0.0 | 0.2 | 0.6 | 0.9 | **1.1 [0.7, 1.4]** | 0.4 |
| Piece placement | -0.1 | 0.0 | 0.0 | 0.3 | 0.4 | 0.7 |
| Pawns/material/kings tables | 0.0 | 0.1 | 0.3 | 0.4 | 0.6 | 0.5 |
| Learned key | 0.6 | 0.6 | 0.6 | 0.6 | 0.5 | 1.1 |

- **Against the bar:** the best key beats its own regression by +0.70 [+0.39, +1.04]. All memories on top of the full regression add +0.36 [+0.03, +0.69] (1.49 total). Mean absolute error goes from 0.0470 to 0.0464; the regression alone gives 0.0465.
- **Curve:** the best key's lead was -0.4, -0.2, +0.2, +0.5, then +0.7 at both 300M and 379M. Extrapolated, not measured: about +1 at 1 billion.

**Controls**
- Shuffled neighbours give 0, or slightly negative when stacked.
- Excluding the same pawn structure drops the best key to 0.4, equal to its regression. Most of the gain is near-duplicate openings.
- For game results, memory adds nothing over a regression trained on results (2.3% against 2.4%).
- Against fresh 200,000-node searches (10,794 positions), the best key explains 0.6% [0.3, 0.9].

**Label noise is not the excuse.** Stored errors correlate 0.79 with errors from the 200,000-node searches, so roughly 60% of the variance is repeatable.

**Why it fails**
- Errors are alike only between almost identical positions. Within a game, for positions at least 12 records apart, the correlation is 0.50 when about one piece differs, 0.28 at about two, 0.13 at about three and 0.05 beyond.
- The nearest stored position is typically 2-3 piece moves away, and there the cross-game correlation is about 0.
- An exact stored match does carry information (correlation 0.48), but only 5% of queries had one, probably mostly openings.
- By contrast, **the previous eight positions of the same game explain 40%** of the error (27% against deep scores). Part of that is their searches seeing the current position. Correction history and the hash table already work in that space; I did not measure how much they capture.

**Overlap with earlier work:** `plan.md` listed retrieval under "not trying now", and I found no earlier test. Correction history is the in-game version.

**Speed:** not benchmarked, since questions 1 and 2 failed. One table read (about 0.1 µs) would cost roughly 10% of a node. The closest thing tested, exact-match structure tables, adds nothing over the regression. The best key needs about 66 bytes a position, so 66 GB at 1 billion, plus a neighbour search.

**Largest honest version:** a multi-gigabyte learned table trained together with the net. Cheapest kill point: this study, or one hashed pawn/king table in a 1/10-scale net. My guess is 2-3% that any cross-game memory gives a real gain. The full regression's 1.1% also says little is left for a small add-on to the net.

**Next:** nothing on cross-game memory. If anyone returns to this area, ask how much of the same-game 40% correction history misses.

**Caveats**
- The learned key was cheap and had collapsed (nearest distance about 0), so it is a weak test of learned similarity.
- Regressions saw 28M positions. Older labels fit the queries less well, which may flatten the curve beyond about 138M.
- One matched-label run briefly used 4.9 GB, over the 4 GB limit. I stopped it and reran smaller.

**State:** nothing of mine is running on the desktop. Cores 4-7 are free, and `~/agent-runs/similar1228` holds 774 MB. The scripts are on local branch `similar-memory-1228` (0cc0ec7a, not pushed), in `experiments/similar-memory/`. I tidied paths and score scaling when saving them and have not rerun that copy. I did not edit `plan.md`.

## When to stop thinking, and less time in the opening

Branch `time-1228`.

**Verdict: closed. A fitted rule for when to stop misses BAR 1 (it needed at least +5 Elo with an interval above zero).** A side finding is alive but unproven: the engine spends too much time in the opening. One constant that moves time to turns 20-55 passed on fresh games in replay. In games it made **+5.3 [-4.1, +14.8]**.

**Replay**
- 10,630 turns from 847 of our own timed games. Each turn was searched to 800k nodes, and every move held was judged by separate searches of 1M and 400k nodes.
- One clock with increment runs through each game. Today's rule is the base, total nodes are equal, and intervals are by game.

| Policy | Elo per game |
|---|---|
| (a) perfect hindsight, at half the nodes | +280 [+263, +297] |
| (b) fitted stopping, usual signals (stability, node share) | -5.2 [-15.1, +4.0] |
| (b) all signals, trend included | -8.0 [-17.5, +1.5] |
| Hand rule, 3 constants, held out (first 5,014 turns) | +6.7 [-3.7, +17.2] |
| **Late tilt, frozen, 5,616 fresh turns** | **+9.2 [+1.3, +17.5]** |
| Reversed tilt, same turns | -8.1 [-17.9, +1.7] |
| **Late tilt, 1,496 games at 10+0.1** | **+5.3 [-4.1, +14.8]** |

**Why stopping fails**
- Each doubling from 25k to 800k is worth 55-73 Elo. The move changes in about 12% of turns: 7-8% get better and 4-5% get worse.
- Which turns gain is almost unpredictable (held-out R² 0.005). In the noise test, R² 0.29 gave +6.8 [-3.1, +17.2] and R² 0.07 gave nothing.
- The hindsight ceiling is mostly luck. On turns where the move changes, I stopped a repeat search at the hindsight node counts. It lost 0.71 [0.54, 0.88] points a turn more than the same repeat search under today's rule.
- Today's signals already work: without them the engine loses about 32 Elo [15, 49] (per-turn replay).
- The gap to the second move was only tested on the 3,400 conspiracy roots, as an estimate from the tree: -3.8 [-10.7, +2.9]. The spread of root values was not tested; I used node shares instead.

**Controls**
- Shuffled signals: -40 [-61, -19].
- Planted true gain with noise: +28 [+16, +40].
- My first, simpler fit failed its planted control. I replaced it with proper optimal stopping before the main data were analysed.

**The tilt**
- Soft time x (60 + 1.6 n)%, where n is the move number minus 8, from 0 to 60. The stopping signals are unchanged.
- Today the first 10 turns get about 140k nodes each and lose 0.44 points a turn. Turns 20-35 get about 62k and lose 1.05.
- **Found after the fact:** I saw it on the first 5,014 turns, then froze the rule and its bar before reading the fresh ones.
- In games, mean time in the first 10 turns fell from 0.52 to 0.39 s; turns 10-50 rose from 0.23 to 0.27 s. Total time was 1% higher, with no losses on time.
- Five games ran at a time on six vCPUs. The website was up, and one analysis at nice 19 ran for the first minutes.

**Two script errors, both corrected**
- The first fresh-data check ran at 1 node per ms instead of 300, so it is void. I reran the same frozen rule and data.
- The first match start ignored the option, because normal builds do not accept tuning options. I threw it away and restarted with a `tune` build, the same binary on both sides.

**Overlap**
- The 21 December study also found no learned stopping rule. New here: one clock for the whole game, traces about 10 times the mean spend, and three times the turns. The answer on stopping is the same.
- The tilt runs against our own tuning, which raised `TmBasePct` from 107 to 131 and so spends more early.
- [Huang, Coulom and Lin](https://www.remi-coulom.fr/Publications/TimeManagement.pdf) and [Baier and Winands](https://dke.maastrichtuniversity.nl/m.winands/documents/time_management_for_monte_carlo_tree_search.pdf) studied time allocation in Go and other games. I saw only search summaries, not the papers.

**Next**
1. Close learned or better stopping. Reopen it only for a signal that predicts the next doubling with R² around 0.3.
2. Test the tilt as a normal candidate after the new net's matches: STC, then LTC, since only 10+0.1 was played. It needs a branch with `TmLateTilt` defaulting to 100. My guess is +3 to +6 Elo, with about 55% odds of passing.
3. If it passes, tune its two constants together with `TmBasePct`.

**State:** london's ob-worker has been running again since about 04:23 UTC, and none of my processes are left. Branch `time-1228` (c2cadcd2) has the option, off by default with the bench unchanged at 146525, plus scripts and bars in `research/time-1228`. Traces and games are in `~/tm1228` on london.

## Cores that work as a team

Branch `team-cores-1228`.

**Verdict: the loss is real and large, about 80 Elo at 8 threads. No form I tried wins back the required quarter, so none counts.** The nearest is playing the move of the deepest finished iteration of any thread. It keeps about a sixth of the ceiling, and its interval on the fresh set touches zero.

**Ceiling: N threads against 1 thread at equal total nodes**

Loss is in hundredths of a point of expected score. Set 1 has 2,349 positions from 800 lines, 1M nodes. Intervals are 95% by line, or by game pair for the match.

| | extra loss | node doublings lost |
|---|---|---|
| 2 threads | +0.033 [-0.028, +0.091] | 0.3 [-0.3, 0.8] |
| 4 threads | +0.096 [+0.032, +0.158] | 0.9 [0.3, 1.3] |
| 8 threads, both runs pooled | +0.155 [+0.092, +0.217] | 1.3 [0.9, 1.7] |
| 8 threads, games at 500k nodes | **-77 Elo [-101, -54]** | 174 games, stopped early for the midnight deadline |

- 8 threads are worth about 40% of their nodes, or 3.2 perfect cores (2.4 to 4.3).
- The fresh set also shows the gap: +0.181 [+0.144, +0.218]. That overstates it, because the server slowed and 8 threads got about 1.2M nodes against 1.5M.

**Where it goes (40 positions, 8 threads)**
- 33% of nodes lie under a search another thread is running at that moment.
- Only about 15% of the work is truly duplicated: distinct (position, depth) pairs are 80% of visits, against 95% for one thread. By my estimate that explains about a fifth of the loss.
- 2% repeats a search already finished elsewhere. 5% continues after another thread had the bound that would have ended it.
- The rest is probably different but less useful work. At equal nodes, 8 threads visit half as many positions at depth 8 or more (5,077 against 10,485), and only 34% of those are in the one-thread tree. I had no baseline for how much two one-thread trees differ.

**Forms: 8 threads, 110 ms, against today's 8 threads (negative = better; the bar is about -0.04)**

| form | set 1 | fresh set, 7,961 positions |
|---|---|---|
| deepest thread's move | -0.030 [-0.080, +0.022] | -0.029 [-0.063, +0.002] |
| the same, plus stopping finished nodes | not run | -0.016 [-0.051, +0.019] |
| stop finished nodes | -0.016 [-0.065, +0.031] | |
| different root move order | -0.007 [-0.055, +0.041] | |
| busy moves put off | +0.069 [+0.006, +0.132] | |
| same, all threads at one depth | +0.020 [-0.035, +0.080] | |
| same, first moves too | +0.004 [-0.050, +0.058] | |
| busy moves reduced one ply more | +0.006 [-0.051, +0.063] | |
| helpers refute the main thread's other root moves | +0.050 [-0.003, +0.104] | |
| shared history tables (25 Dec build, against itself) | -0.006 [-0.065, +0.055] | |

- Deepest move, both sets pooled: -0.029 [-0.055, -0.002], very roughly 14 Elo. I picked it as the best of about ten, so set 1 flatters it.
- Set 1 alone cannot exclude a quarter of the ceiling for several forms. Only the deepest move, alone and with stopping, got the larger test.
- I ran no games for any form.

**Controls**
- Today's build run twice: +0.020 [-0.035, +0.075], no difference, as it should be.
- Random skipping: +0.007 [-0.020, +0.035] over both sets, also no. On set 1 alone it looked as good as the best forms (-0.025).
- Planted effect, one thread at half the nodes: found, +0.140 [+0.089, +0.195].

**What blocks it:** putting off busy moves did cut the 5% to 2-3% and duplication slightly, yet play did not improve. Avoiding repeats attacks only the small part of the loss.

**For the best-first tree on france:** with 8 cores it must beat about 3.2 cores' worth of perfect one-thread search. To reach a quarter of this ceiling it needs about 4 cores' worth. Avoiding duplicates is not enough; the extra work must go where one thread would have gone.

**Overlap**
- The 25 Dec study tried deferral, depth spreads and shared tables, judged by time to depth.
- Its combined build, which includes the deepest move, stands at +0.7 Elo [-13.7, +15.1] after 472 of 1,000 games. That neither confirms nor excludes a gain.
- Published reports are informal and disagree: one developer had [Lazy SMP ahead of ABDADA at 8 threads](https://talkchess.com/viewtopic.php?p=631851), another [ABDADA ahead on 2 cores](https://talkchess.com/viewtopic.php?p=729172). I did not find an equal-node Elo comparison.

**Next (odds are my judgement)**
- Deepest move alone, 8 against 8 threads, about 1,500 games, only before an event with many cores. About 50% that it is worth 5 Elo or more.
- No more schemes to avoid repeats: under 10% that one reaches 20 Elo.
- A different division of work, such as the best-first tree: about 10%.

Nothing here changes the single-core rating.

**State:** nuremberg's ob-worker is running again since about 03:31 UTC. Branch `team-cores-1228` (not for merging) has the switches, and `lab-team1228/` has the scripts and the bar written beforehand. Raw results are in `~/team1228` on the server. With all switches off, bench is unchanged at 146525.

## Fortress solver

Branch `fortress-1228`.

**Verdict: closed, no solver built.** Recognising dead positions for free is worth about +0.8 Elo [0.15, 1.44] against opponents within 100 Elo of us. The bar was 2 at the upper end.

One reading touches the bar. If the oracle is never allowed to lose anything (each game's gain cut off at 0, which counts noise as gain), the total is 1.50 [1.02, 2.01]. I had fixed the plain difference as the main number before that pass, so I keep "closed".

**Data:** 14,400 ladder games of 24-26 Dec at 120+1, more than 5 pieces on the board, score held for 20 or more consecutive moves.

| Score held at or above | We stood better, drawn | Opponent stood better, drawn |
|---|---|---|
| 1.0 | 209 (1.45%) | 166 |
| 1.5 | 50 | 51 |
| 2.0 | 17 | 18 |

At 1.0, the loosest bound (every such draw becomes a win) is 5.0 Elo, so the count alone did not decide it. At 1.5 it is 1.2 and at 2.0 it is 0.4.

**Ceiling, from playouts of main against itself (about 10k nodes a move, intervals by game):**

| | All opponents | Within 100 Elo |
|---|---|---|
| Better side: avoid the move that kills the game (57 of 209 games) | +0.42 [0.06, 0.81] | +0.54 [0.09, 1.03] |
| Weaker side: head for a fortress (55 of 390 losses) | +0.18 [-0.09, 0.46] | +0.24 [-0.17, 0.70] |
| **Both** | **+0.60 [0.15, 1.06]** | **+0.78 [0.15, 1.44]** |

- **Why it is small:** at the killing move, the best alternative scored 0.61 against 0.56 for the move played.
- **Classes:** 67 of 167 games were already dead by the tenth move of the run. Of those, 28 were opposite bishops, 10 rook endings and only 2 locked pawn chains, the class a solver would handle first.

**Controls**
- **Must say no:** 0 of 31 won games were called dead.
- **Known fortresses:** a fully locked chain with an extra rook (our score +5.2) and Penrose's position (-22, FEN from memory) were drawn 8 of 8.
- **Planted effect:** locking the chain drew 8 of 8, opening it won 8 of 8.
- **Adjudication:** I played on 91 of the 2,900 adjudicated wins with more than 5 pieces. None was drawn in both playouts, and one was drawn once. That still allows up to about 4% hidden cases.

**Limits**
- The design changed during the run. After 5 games I added a missing baseline. After 161 games I replaced that pass with a search for the killing move, because games that died later had been counted as 0. PLAN.md records both changes.
- The samples were cut short by the new deadline.
- 10k nodes a move is far weaker than ladder play, which may understate wins that need precise play.
- Only 2 or 3 alternatives were tried at each decision.
- Runs shorter than 20 moves are not covered.

**The cheaper cousin, "no progress" scaling**
- **What we have:** the static score already fades with the 50-move counter, as score x (180 - clock) / 180, merged at +6.2 [2.6, 9.8].
- **Flat score as a draw forecast:** adding how the score moved over our last 10 moves cuts held-out forecast loss by 3.6% [2.5, 4.8] over score plus clock. That passes my 2% bar; the shuffled control gave -0.03%. This uses the score's history in the game, not its change with search depth, which I did not test.
- **Why I would not build it:** piece count alone gives 12.9% [10.1, 15.2], and flatness adds only 1.4% [0.7, 2.2] on top. `eval-drawish-pawns`, a similar scaling by the better side's pawns, also forecast well offline and then lost 9.2 Elo [-17.6, -0.9] in games (22 Nov).

**A real version** would keep only part of 0.8 Elo, because it must pay for each check and would miss most classes. No prototype was built, so the cost of asking is not measured.

**Overlap:** `tried.py` finds no earlier fortress work here. In the literature, [Guid and Bratko](https://ev.fe.uni-lj.si/1-2-2012/Guid.pdf) detect fortresses by scores that stay flat as depth grows; I saw only search extracts, not the full paper.

**Next:** nothing on this line. My odds that a fortress solver gains 2 Elo are about 2%, and about 5% for a flat-score scaling.

**State:** my jobs on barking have ended, so the spread study can have the whole server; its ob-worker is off, as you asked. The local branch `fortress-1228` has no commits and nothing was pushed. Plan, scripts and playout results are in `~/rustduck-data/reports-1228/fortress`. The parsed games (`games.jsonl`) are only on barking in `~/fortress1228`. plan.md line 113 still says "running"; I did not edit it.
