# Does self-play that finishes its depth train a better net? (26 December 2026)

Written before any data of the new kind was used. Scripts: `tools/data-finish/`.

**Question.** All our self-play stops dead at 5,000 nodes: the unfinished depth is thrown away. In matches, finishing the depth
at the same average is worth +60.6 [52.9, 68.4] Elo. Does it also make better training data?

## Data

| | hard (exists) | finish (new) |
|---|---|---|
| Program | `datagen-raw` 4f7c4318, net 2441f8e1, label scale 1024 | the same file on the servers |
| Limit | `5000` | `200000 softnodes=2250`: stops after the first depth that ends past 2,250 nodes |
| Average nodes a move | 4,996 | 5,010 expected; must stay within 1% of 4,996 |
| Seed | 900001, games 1,697,000 to 2,976,999 | 900102, a million game numbers a machine |
| Positions | 111,374,446 (seven files of 20 December) | the same number, cut from the end |

- Everything else is equal: 8 or 9 random plies, the +-400 opening check, adjudication, the 50-move handling, 16 MB hash shared by both
  sides, and the filters (no checks, captures, promotions, mate scores).
- The 140.9M positions of 18 to 19 December come from an older engine and net (`4352b5d2`), so they stay out. A finishing twin would need
  that engine and its own limit (2,300 gives 5,231 +-107).
- Proof of the engine: the source built on another machine gives the first 200 records of a file of each batch byte for byte.
- **How the limit was found** (whole games): 1,800 gives 3,998 +-118 (100 games), 2,300 gives 5,111 +-46 (910 games).
  At 2,300 the median is 4,030, a tenth of the moves use under 2,561, a tenth over 8,746, one in a hundred over 18,991. One move in 115,711
  reached the cap. Mean finished depth 8.62; hard has 8.25.

## Nets

- **From random weights, never from an existing net.** On 19 December nets of this data size started from a trained net, and longer training
  made them worse (loss 0.0202 after 1 pass, 0.0209 after 4, 0.0230 after 16): they forgot the start and learnt positions by heart. A
  difference between the data would drown in that.
- **Small input layer:** one mirrored king bucket (1.2M input weights instead of 76M), H1536, pairwise head, 8 output buckets. Afterwards the net is
  widened to the `kb64-a` shape without training (checked: same loss), so a normal engine can play it.
- Batch 16384, rate 1e-3 to 1e-6, lambda 0.5, `--wdl-skip 4`, the same number of samples for both sides.
- **Passes** (2, 4 or 8) are chosen on the hard data alone, by the loss on T80 March, which neither program made. If that favours hard at all, it is against
  the new data, never for it.
- **Four seeds a side**, hard and finish in turn, about 2 to 3 hours on the 1080 Ti in all (estimate; the pilot measures it).

## Games and verdict

Each seed's finish net against the same seed's hard net, 100,000 fixed nodes, UHO openings, 4,000 games a pair, 16,000 in all (the games of two pairs of 8,000, but
the luck of a single training weighs half as much in variance).

- The result is the mean of the four pairs. Its 95% range uses the larger of the game error and the spread between the pairs (t, 3 degrees of freedom).
- **Yes:** lower end above 0 and mean +5 or more. New data is made by finishing.
- **No:** upper end below +5. We keep the hard limit, or whatever is cheaper.
- **Unclear:** anything else. No second try with other settings on the same data.
- **Smallest effect:** games alone give +-3.1. With an assumed training luck of 3 Elo a net the total is about +-5, so +10 shows almost surely, +7 in four of five
  tests, +3 not at all. The training luck is a guess until the four pairs are in.
- Losses are reported and never decide: on 19 December the net with the better self-play loss lost its match by 12.5.

## What the answer will not say

- The finishing kind also gives other positions and other results. Reported beside the verdict: positions kept, game length and draws. If draws differ by more than
  2 points of 100, a yes could come from that.
- It is a small net on 111M positions. Whether the gain survives in a mix of 21 billion is another question.
- "Settled" (stop when the best move is stable) needs a newer engine and is a later test.

## With less data

Machines are lent only when idle. 111M is the full test. With 60M the hard side is cut to the same games count and the same test runs, but
passes are chosen again and learning by heart starts earlier: a yes stays a yes, a no would then be weak.
