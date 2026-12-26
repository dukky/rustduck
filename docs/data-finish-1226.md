# Does self-play that finishes its depth train a better net? (26 December 2026)

Written before any data of the new kind was used. Scripts: `tools/data-finish/`.

**Question.** All our self-play stops dead at 5,000 nodes: the unfinished depth is thrown away. In matches, finishing the depth
at the same average is worth +60.6 [52.9, 68.4] Elo. Does it also make better training data?

## Data

| | hard (exists) | finish (new) |
|---|---|---|
| Program | `datagen-raw` 4f7c4318, net 2441f8e1, label scale 1024 | the same file on the servers |
| Limit | `5000` | `200000 softnodes=2225`: stops after the first depth that ends past 2,225 nodes |
| Average nodes a move | 4,996 | 4,981 in the first 22,000 games; must stay within 1% of 4,996 |
| Seed | 900001, games 1,697,000 to 2,976,999 | 900102, a million game numbers a machine |
| Positions | 111,374,446 (seven files of 20 December) | the same number, cut from the end |

- Everything else is equal: 8 or 9 random plies, the +-400 opening check, adjudication, the 50-move handling, 16 MB hash shared by both
  sides, and the filters (no checks, captures, promotions, mate scores).
- The 140.9M positions of 18 to 19 December come from an older engine and net (`4352b5d2`), so they stay out. A finishing twin would need
  that engine and its own limit (2,300 gives 5,231 +-107).
- Proof of the engine: the source built on another machine gives the first 200 records of a file of each batch byte for byte.
- **How the limit was found** (whole games): 1,800 gives 3,998 +-118 (100 games), 2,300 gives 5,111 +-46 (910 games),
  2,250 gave 5,043 on the servers (5,000 games, 0.9% too many: kept apart, not used), so 2,225 it is.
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

Machines are lent only when idle. 111M is the full set. If collecting stops earlier, `gather.sh` cuts the hard side to the same number of positions and the
same test runs; from about 90M on the difference is of no account. Near 60M learning by heart starts earlier: a yes stays a yes, a no would be weak.

## Would OpenBench's own datagen do this work?

**No: our own `datagen` behind the worker is better.** Read in the client and server code of our copy (version 57), measured on one server.

| | OpenBench datagen | `collect.sh ... behind` |
|---|---|---|
| Speed, hard 5,000 nodes, 4 games at once, 400 games, twice | 656 and 650 moves a second, plus set-up and upload for each batch | 819 and 814: **1.25 times as fast** |
| Gives way to a test | only when its batch of games ends; a new test does not interrupt it | within about a second; the block is played again |
| Rules | two programs with separate tables, so the same soft limit gives fewer nodes; resign after 2 moves each at 1,000 and draw after 5 each at 10 fit; ends at once on a mate score: missing; 400-ply cap: no field for it | exactly those of our old data |
| Openings | needs a `genfens N seed S book B` command in the engine (missing); random seeds from the server, so no batch can be made again | any block can be made again, byte for byte |
| Finishing the depth | needs a new engine option (missing) | exists |
| Output | games as compressed PGN, about 400 bytes a game: 0.5 GB for 111M positions, stored on the OpenBench server (77 GB free); can be downloaded only after the workload has ended | packed or text blocks on each machine |
| Conversion | a new reader that replays the moves, applies the filters and multiplies the score; nothing is lost, as the PGN keeps 1/100 pawn, our search's own unit | none |

What OpenBench would add is one list of all jobs with priorities. `behind` starts only after the machine's OpenBench worker has had nothing to do for 90 seconds and stops when it starts
anything. Rehearsed with a stand-in for the worker, not yet with a real one.

## State, 26 December 10:40 UTC

22,000 games, 2.1M positions, on four lent servers. Against the seven hard files (figures in brackets, from the four of them with totals): 4,981 nodes a move (4,996), mean
finished depth 8.53 (8.25), 95.9 positions a game (96.2), 134.8 plies (135.5), 75.9% of positions kept (75.8%), draws 43.0% (44.1%). Every block passes a check of its records.
A replay of 120 games on another machine gave the same records byte for byte, and all 15,314 searches in them ended with a finished depth.

From 11:01 UTC a fifth server and the desktop's processor help (six threads, cores 4 to 7 left free): the desktop gives the first 300 games of the seed
byte for byte as a server does.

## Label errors, known before any net was trained (26 December 13:46 UTC, by the agent that studies search limits)

6,250 self-play positions, today's engine, about 5,000 nodes on average for each way, compared with searches of 1,000,000 nodes. Mean squared error of
finish against hard: +3.9% (-4.5 to +13.2) on the positions that training would keep, -0.2% (-7.0 to +7.6) on all. For scale: doubling the nodes of hard takes
14% off. So the labels are not measurably better, and a "yes" would have to come from better games. That makes a gain of 10 Elo less likely. The design, the marks and the games
stay as written: label error has predicted nets badly here before.

## The set, 26 December 18:18 UTC

840,000 games, **80,867,763 positions** (4,980 nodes a move, finished depth 8.54, draws 43.3%), stopped at 17:15 UTC and not topped up. The hard side is cut to the same number:
five whole files of 20 December and the first 762,337 positions of a sixth. Every file was read back and its count is right. With fewer positions, learning by heart starts a little earlier, so
a "no" is slightly weaker; the marks stay.
