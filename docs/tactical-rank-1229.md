# Two ideas for better nets: tactical positions, ranking moves (29 December 2026)

Research branch, never merged. Fixed before any result.

## A. Tactical positions: ceiling
`src/aid.rs`. A node is *tactical* if the side to move is not in check and has a capture or promotion that does not lose material (SEE >= 0),
a wider set than "best move is a capture", so generous to the idea. In check the search never asks the net, so checks in the data cannot matter.
At negamax nodes with depth 1 to 5 the static value (after correction history and the hash bound) is replaced by the score of a separate search of
500 nodes with its own hash table (cleared each time), histories and evaluation cache; its nodes are not counted; answers are remembered by position within the game.
Changed: razoring, reverse futility, null move condition, improving, futility and late-move pruning by futility. Not changed: the raw value in the
hash table, correction history (it goes on learning the net's error), stand pat in quiescence.

Arms, 10,000 counted nodes a move, 1,000 games each against main, UHO openings:
- `a` tactical nodes; `b` as many quiet nodes chosen by a hash of the position; `c` tactical nodes get their own net value plus the correction
  (search minus net) of an unrelated tactical node, the same sizes as `a`. A stranger's value itself would lose trivially.
- `plant`: main with 15,000 nodes, which the match must see.
- **Bar: `a` >= +60, at least 30 above `b`, lower end above zero.**

**Why the bar alone is too kind, and the fairer ceiling.** A 500-node search looks deeper than the node it serves (depth 1 to 5), so `a` also buys free search,
which no net gives. The best nets known to us have about 30% less loss than ours at tactical positions (466 to 325, `learn-1228`), and 33% less at quiet ones.
Moving our value a fifth of the way to the search's removes 36% of the squared distance. So:
- `f` tactical nodes, value moved 20% of the way, also as stand pat in quiescence (a real net would be better there too); `g` the same at as many quiet nodes. 2,000 games each.
- `f` is about what the best net known would gain from tactical positions alone. **If `a` passes, the full attempt is proposed only if `f` is at least +15 with its lower end above zero.**
  If `f` cannot be run for its cost in quiescence, it is run on depth 1 to 5 only and said so.

**Changed after counting nodes and cost, before any game (09:50 UTC).** At 10,000 nodes about 3,600 nodes a move are tactical and 2,000 quiet. So `b` takes all quiet nodes and `a` all tactical ones: `a` has more nodes to
gain from, and if it is still not 30 above `b` the idea is closed; if it is, `a` is thinned to the number of quiet nodes and played again. A move costs 1 s on the Mac and 5 s on canada, a game a minute and five. So `a` and `b` are
played side by side in chunks on the same openings, up to 1,000 games each, with one look at 400 each: stop if the upper end of `a` is below +60, or the upper end of `a` minus `b` (by chunk) below +30, or if both parts of the bar are met
with the whole interval. `c` gets 200 games.
**10:00 UTC, still before any result:** the Mac went on battery and is out; the two servers are slow. Looks from 100 games each on, every 100, with 99% intervals instead of the one at 400.

**11:35 UTC, after about 400 games each** (`a` +110 [+88, +133], `b` +64 [+43, +86], `c` -368 after 70 games, stopped): `a` clears +60, and the thinned arm `a2` (515 in 1,000 tactical nodes, the number of quiet nodes `b` uses) is played now on the
openings `b` has played: the brief asked for as many quiet nodes as tactical ones, so `a2` minus `b` is the comparison the bar of 30 means. `a` and `b` stop here. Then `f`, 1,000 games instead of 2,000 (time), with its bar of +15 and a lower end above zero; `g` only if `f` passes.

## B. Ranking moves
The 3,766 positions of `rule-search-1228` with a deep value for every legal move. Every net values each child by quiescence search (our own, same code in every build) at full window.
- **Ordering error** (the one candidate, fixed): over all pairs of moves of a position whose deep values differ, the cost (difference in expected score) of each pair that the net orders wrongly, divided by the sum over all pairs; mean over positions.
- Described only: loss of the move the net likes best; the same with a soft pair loss; quadratic error of the children's values.
- Nets: all of ours with a fixed-node match (100k) on OpenBench and a file on its site, joined through common opponents; Elo by weighted least squares over the matches.
- Loss for comparison: val-g19 sample, each net at its best scale, and the figures recorded in the documents where they exist.
- **Bar: scatter (standard deviation of the residuals around the line, game noise removed) at most 3.6 Elo, and smaller than the loss's on the same nets.** Also shown without the nets with
  relation inputs, whose gain of 70 Elo would make almost any measure look good. Control: deep values shuffled among the moves of a position must predict nothing.
- Judge: 500 positions valued again by Stockfish (benchmark use); the ordering error against its values must rank the nets the same way.

## Results

### A. Tactical positions: closed by the rule
10,000 counted nodes a move against main, 95% by opening:

| arm | games | Elo |
|---|---|---|
| `a` all tactical nodes, depth 1 to 5 | 488 | +106 [+87, +127] |
| `b` all quiet nodes | 460 | +66 [+46, +86] |
| `a2` tactical nodes thinned to the number of quiet ones | 400 | +37 [+13, +60] |
| `c` corrections of other tactical nodes (control) | 72 | -361 [-505, -275] |
| `f` 20% of the way, tactical nodes, quiescence too | 560 | +87 [+70, +104] |
| `g` the same, quiet nodes | 500 | +105 [+85, +125] |
| `a2` minus `b`, same openings | 360 | **-31 [-64, +1]**, needed +30 |
| `a` minus `b` | 460 | +42 [+14, +70], but `a` has 1.9 times the nodes |
| `f` minus `g` | 500 | -15 [-43, +12] |

- `a2` and `b` have equal counts but not equal cover: `b` corrects every quiet node, `a2` a random half of the tactical ones, so neighbours are valued in two ways. Half the nodes gave a third of `a`'s gain, so this costs `a2` something. The full arms `f` and `g`
  do not have that fault, and show no advantage for tactical nodes either.
- `f` clears its own bar of +15, but that bar only counted after a pass.
- Limits of `f` and `g`: a fifth of the way to a 500-node search always points the right way, which no training does; it sees tactics no static value can see; 10,000 nodes make gains look larger than long games. They are upper values, not forecasts, and must not be added.
- Stopped before the 1,000 games planned (`f`, `g` and all others) at the coordinator's word, after the results were seen. The planted arm (15,000 nodes) was not played; the large gains of `a` and the loss of `c` show that the match sees effects.
- Until 10:00 UTC the engine copied the net's whole state at each aided node: seven times slower, same counts on four positions; those games were discarded.

### B. Ranking moves: closed, the bar is missed by far
39 of our nets, 33 matches at 100k nodes (OpenBench), 3,766 positions with a deep value for every move. Scatter = standard deviation of a pair around the line, game noise removed.

| measure | all 33 pairs | 26 without relation inputs | 7 with them | right sign, Elo beyond 5 |
|---|---|---|---|---|
| **ordering error (registered)** | **25.9** | 13.3 | 13.6 | 82% |
| validation loss, same nets | 13.3 | 9.2 | 4.5 | 94% |
| children's values | 21.4 | 11.5 | 8.6 | 94% |
| best against second | 31.0 | 12.6 | 42.7 | 59% |
| first five | 13.2 | 12.7 | 2.1 | 88% |
| on both sides of a bound 3 points below the best | 14.7 | 11.9 | 7.5 | 82% |
| quiet moves only | 20.9 | 12.0 | 11.5 | 76% |
| shuffled moves (control) | 40.2 | 15.3 | 43.8 | 59% |

- The 14 data and target pairs hardly differ in Elo, so no measure can be told from another there. More own data changed the ordering error most (25% own +0.49, 60% own -0.28) and the games not at all (-4 and -1): it follows our own engine's taste.
- Whole families left out, rms error of the prediction, ordering error / loss: data 31.5 / 8.7, king layout 11.8 / 6.4, relations 51.9 / 31.9, size, heads and length 10.8 / 21.7.
- Stockfish 17.1 as the judge (500 positions, 50,000 nodes a move): it ranks the nets much as our values do (0.84; 0.75 without the weakest), and the registered measure is no better: 30.4 over all, 13.7 without relations.
- Lead found by looking, not a result: with Stockfish's values, the plain error of the children's values scatters 10.9 (loss 13.3), and 5.7 against 9.2 without relations.
- The loss's own scatter is larger here than the 3.8 of 22 December: relations gain far more than their loss says, and val-g19 favours the 1.0 net, which made it.
- Untested: whether training with a pairwise term helps. What failed is the evidence for it that old nets could give. The table per net is `tactical-rank-1229-nets.tsv`.
- A first run was thrown away: the new commands had used the hand-written evaluation, all nets gave the same numbers.

### Where the net is asked, and what it was taught
70,471 static values asked for in 198 searches of 100,000 nodes; 15,000 positions each of our own data and the Lc0 data. "Best move noisy": the best move of a 500-node search is a capture or promotion.

| | tactical (sound capture available) | best move noisy | median distance static to search, tactical / quiet |
|---|---|---|---|
| search, all | 62% | **46%** | 162 / 41 |
| quiescence; depth 1; 2; 3 to 5; 6 up | 60; 63; 65; 66; 62% | 44; 46; 49; 50; 47% | 160 / 38 in quiescence |
| pieces 0-7; 8-15; 16-23; 24-32 | 27; 49; 67; 72% | 23; 34; 51; 53% | |
| static within 100 of the bound | 53% | 36% | 88 to 106 / 30 |
| static 300 or more above the bound | 78% | 59% | 200 / 71 |
| training, own data | 24% | **6%** | 32 / 25 |
| training, Lc0 data | 25% | **6%** | 22 / 15 |

- Both sources are filtered: our generator, and our converter for the Lc0 files (`binpack`: in check 3.2%, move played a capture 10.9%, promotion 0.2% of the raw positions dropped; `docs/t80-data.md`). The trainer drops nothing by kind; `--wdl-skip` goes by the result.
- The Lc0 captures come with their labels: converting again without the capture filter would give about 0.18 capture positions for each one kept. Checks are useless, the search never asks there.
- Part of the distance is only the capture about to be made, which quiescence finds by itself.
