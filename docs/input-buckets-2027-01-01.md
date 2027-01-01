# Are our input buckets right? (1 January 2027)

Asked by the owner. Branch `input-buckets-0101`. Nothing is merged, queued or trained on the card. **M** measured here, **E** from our earlier records, **P** public prose of others, **G** my estimate.

## 1. Answer

**Keep `kb64-a` for the next full net. No arm on the card before it.**

- **Nobody had checked since the attack inputs came. They did not replace the buckets:** squeezing finished nets into fewer blocks hurts a net with attack inputs 0.9 times as much as the same net without them. They took over about a quarter of what the king's square says, nothing of what the material says.
- **All buckets together cost about 10% of a node's time and, by estimate, a fifth of the card's.** Half as many blocks would give back only 2.4 ±2.7%, about 2 Elo.
- **Fewer blocks would most likely lose more than that, but this is a judgement, not a proof.** No net without king blocks, or with fewer than 64 blocks, has been trained at 1/10 scale with attack inputs. My small nets prefer five blocks by material alone, at every amount of data I could give them; they also get a comparison wrong whose answer we know, so by the rule fixed beforehand they do not count.
- **More blocks:** others went from 64 to 96 with attack inputs in and report +2 to +3. Ours are already split by queen and material. The card's trainer stops at 64, so it is nothing for this net.
- **"Small first, split later" is what we do:** every run starts from a one-block net, and a shared row under all blocks is trained along.

## 2. What we have

- **Each side reads one of 64 blocks of 768 rows** (6 kinds of man x 2 colours x 64 squares). The block comes from its own king's square (mirrored, so that it stands on files a to d) and from the pieces it faces:

| faces | king blocks | share of positions (M) |
|---|---|---|
| no queen, 0 to 4 points | 16 | with the next row 23% |
| no queen, 5 to 7 | 15 | |
| no queen, 8 and more | 15 | 28% |
| a queen, 9 to 27 | 9 | 24% |
| a queen, 28 and more | 9 | 25% |

- **Size:** 49,152 rows of 1,024 bytes, 50 of the file's 89 MB. The attack rows are the other 38.
- **Very unequal use:** four blocks get 38% of all positions, the rarest under 0.05%.
- **In search (M, 57 positions from games, 5.4 million nodes):** of all updates of one side 11.0% are refreshes, that is 0.27 an evaluation, 5.8 rows each. On the same tree:

| blocks | one (mirror only) | 5, material only | 16, king only | 32 | **64, today** | 122, ten bands | 128, finer king squares |
|---|---|---|---|---|---|---|---|
| refreshes, % of updates | 1.1 | 4.0 | 9.0 | 8.9 | **11.0** | 14.0 | 12.5 |

## 3. What it costs

**Time (M).** Engines with each layout whose blocks all hold the same rows: same values, same tree to the node (bench 11: 530,509 for all). AVX2, six-core Broadwell server with nothing else running, CPU time a node against the mean of two copies of today's:

| blocks | one | 5 | 16 | 32 | **64** | 122 | 128 |
|---|---|---|---|---|---|---|---|
| six engines at once | **-10.0 ±2.4%** | -7.6 ±2.7 | -4.6 ±2.9 | -2.4 ±2.7 | 0 | +1.9 ±3.0 | +0.5 ±2.6 |
| one engine alone | -8.0 ±5.8 | -3.1 ±4.1 | -4.4 ±3.6 | +0.3 ±5.9 | 0 | +5.0 ±4.5 | +1.0 ±4.8 |

- **All input buckets together cost about a tenth of a node's time**, 11 Elo at 10+0.1 and 8 at 60+0.6. Going from 64 to 32 gives back about 2%, going to 128 costs 1 to 2%.
- The two copies of today's engine differed by 1.3 ±3.1% and -3.5 ±3.7%: differences under 3% mean nothing alone. One kind of machine; AVX-512 not measured.
- Six engines at once do not make it clearly worse: the table is large, but few of its rows are in use at a time.

**Training.** Sixteen blocks trained at 1.47 million positions a second on the card, 64 at 0.88 to 0.95 (E, 1,536 columns, no attack inputs, trainers of different days). With today's inputs at 0.67 to 0.79 million the blocks' part is smaller:
I estimate **about a fifth of the card's time, 5 to 6 of 28 hours for 68 billion positions** (G). On the processor, small nets (M): 920 seconds with 64 blocks, 846 with 32, 773 with five.

**Data.** In a full run of 68 billion positions the rarest block sees some tens of millions, a block of 1% over a billion. In a small net of 100 million, 680 times less. Section 5 shows what that does.

## 4. What it buys

**Before the attack inputs (E, games):**

| step | equal nodes | timed |
|---|---|---|
| 8 to 16 king blocks | +6 ±5 | |
| 16 to 32 king blocks | +3 and -4, each ±8 | |
| material bands on 16 king blocks | +6.6, +6.1 (by all men), +6.4, +20.9 (by what each side faces) | +11.8 ±5.1, full size |
| `kb64-a`, same number of blocks shared out better | +6.1 ±3.8 | +6.5 ±4.1, full size |

**After them: no layout was ever compared.** Every net with attack inputs on the card is `kb64-a`; the small processor nets used 8 king blocks.

**Merging (M).** Loss added on val-g13 / val-g19 / T80 March when a finished net is squeezed into fewer blocks without training:

| net | one block | 5, material only | 16, king only | 32 |
|---|---|---|---|---|
| 1/10 scale, 1,536 columns, **no attacks** | 17.6 / 21.9 / 13.3% | 9.2 / 11.5 / 7.2 | 9.8 / 12.6 / 8.1 | 2.7 / 3.2 / 2.3 |
| the same with **attacks** | 16.1 / 19.3 / 11.9 | 6.9 / 8.5 / 5.8 | 12.0 / 14.1 / 9.1 | 2.2 / 2.5 / 1.9 |
| *ratio, mean* | *0.90* | *0.76* | *1.16* | *0.81* |
| full size, no attacks (net of 24 December) | 67 / 70 / 37 | 49 / 46 / 22 | 39 / 41 / 25 | 9.9 / 8.4 / 6.7 |
| full size, attacks (today's) | 67 / 68 / 35 | 27 / 25 / 14 | 44 / 44 / 26 | 6.3 / 5.1 / 4.2 |

- **The attack inputs did not take over what buckets give:** nine tenths are still there, above the bar of three quarters. They took a quarter of what the *king squares* say (nearly half in the full nets, which also differ in width); *material* counts for as much as before or more.
- **These figures are far too large as prices.** Where the truth is known, merging four bands into none cost 2.1 to 3.3% and training without them 0.5%. Only the comparison with and without attacks is to be used.
- Trained on for 20 million positions, the 1/10 net (1,024 columns, attacks and pawn pairs) squeezed into 32 blocks is still 0.9 to 1.3% behind the same net in 64 trained on alike (2% before), in 16 king blocks 3.0 to 3.7% (14 to 21% before). Both were still falling.

**Others (P).** With attack inputs in the net the strongest have *added* blocks, by the same two facts as ours:

| engine | blocks | result |
|---|---|---|
| [Stockfish, October 2026](https://nextchessmove.com/dev-builds/sf14/5c4cef0bfe61fb3249178b2bcf21f5673557efe7) | 32 to 64: king square x enemy queen or not, with 32 output heads | +4.2 ±3.1, +3.6 ±2.9; either part alone failed a test for no loss |
| [Stockfish, two weeks later](https://nextchessmove.com/dev-builds/sf14/ff7cee4244ec96ea488c402669e3674c0574dce6) | 64 to 96: a third block without queens and rooks | +2.4 ±2.2 fast, +2.7 ±2.4 long |
| [Gaia](https://huggingface.co/jromanghf/gaiachess-networks) | 12, then 64, now 96 | not stated |
| [Triumviratus](https://github.com/Tors3/Triumviratus/releases) | six by material for each king block (eight in 8.1), chosen by what each side faces, with the queen as a border | +10.3 ±4.3 for its 8.1 net, several changes in one |

(Stockfish's Elo computed here from its published wins and losses; tests that stop on a verdict read a little high.)

## 5. Small nets

128 columns, `H` and val-g13 at the net's own best scale, loss against `kb64-a`:

| inputs | data | read | 32 | 16, king only | 5, material only | one |
|---|---|---|---|---|---|---|
| pieces only | 250 million related positions | 100 million | -0.50 / -0.90% | -0.35 / -0.72 | **-1.05 / -1.47** | +0.20 / +0.03 |
| attacks, pawn pairs | the same | 100 million | -0.63 / -0.51 | -0.71 / -0.66 | **-1.41 / -1.56** | -1.08 / -1.12 |
| attacks, pawn pairs | 400 million, one in three read | 100 million | -0.26 / -0.44 | | **-0.49 / -0.87** | |
| attacks, pawn pairs | 400 million, all read | 400 million | | | **-0.60 / -0.40** | |

(Minus = better than 64 blocks. One seed. The held-out set `H` of the lower two rows leaves out the added games.)

- **They fail the test set for them.** Without attack inputs 64 blocks beat 16 at 1/10 scale by about 0.9% of loss and in games; here they lose by 0.35 to 0.72%. So the ranking is not used, neither for fewer nor for more blocks.
- **Why they probably mislead: rare rows.** On less related data the lead of the five blocks falls from 1.4 / 1.6% to 0.5 / 0.9%, with four times as many positions to 0.6 / 0.4%. At 400 million the net with 64 blocks is 1.0% *better* on the positions it trains on and worse on others: it learns the rare rows by heart.
  The full run has 16.4 billion different positions, 41 times as many, for 8 times the columns. **More and less related data helped the 64 blocks in three of four readings, and has not turned the ranking.** The turn is an extrapolation, backed by the 1/10-scale results without attack inputs.
- **A warning in it all the same:** the full run reads each position 5.8 times and learns some 2.5 to 3% by heart (`net-gap-1231`). More different positions should help our layout more than a leaner one.
- **Splitting a trained net:** the 1/10 net in 64 blocks, each doubled by the wing on which the enemy king stands, trained on for 20 million positions: 0.07 to 0.13% *worse* than 64 trained on alike. No sign of a gain, but far too short to close it.
- Not reached in the time: the coin layout, ten bands, own queen, finer king squares, a second seed.

## 6. The options

Elo at 60+0.6 for a full net against today's layout, G unless marked. 1% of loss = 25 Elo, 1% of time = 0.8.

| option | time (M) | guess [range] | odds of +3 or more | verdict |
|---|---|---|---|---|
| no buckets | -10% | -20 [-45, 0] | 3% | no |
| five blocks by material, no king squares | -7.6% | -8 [-25, +5] | 10% | the one cheap surprise left; an arm *after* the full net, 2 to 2.5 h |
| 16 king blocks, no material | -4.6% | -12 [-22, -3] | 2% | no: bands won 12 Elo and count for no less now |
| 32 blocks | -2.4% | -3 [-9, +3] | 6% | no |
| **64, today** | 0 | 0 | | **keep** |
| 96 to 128 (finer bands, own queen, enemy king) | +1 to +3% | +1 [-3, +5] | 20% | after the full net; the CUDA trainer needs more than 64 blocks and 32-bit row numbers, and the net file of 100 MB as 16-bit numbers comes to 150 MB |
| buckets on part of the columns | about half the price, not measured | -3 [-10, +3] | 7% | no: new kernels for 4 Elo of time at most |
| rows shared between blocks of a kind | 0 | 0 | 5% | tried on 22 December: 0.3% worse |
| start with 32, split for the last third | 0 | 0; saves perhaps 5% of the card's time | 3% | no |
| more output heads (8 to 32) | about 0 | +2 [-1, +5] | 30% | better than more input blocks; its own arm |
| attack rows by block | many times the memory | | | no: waiting for rows is their largest cost already |

**An arm before the full net?** No. Both candidates have a tenth of a chance or less to change the choice. If the card is free for 2 to 2.5 hours later: `b5` at 1/10 scale with pawn pairs, against an existing control of the same seed. Bar: its loss on val-g13 and val-g19 at most 0.2% above the control's, then 4,000 games at 10+0.1, at least +3.
It needs the layout in the trainers and the engine as a constant (the table is in `scripts/diag/buckets/layouts.py`) and a review.

## 7. Unsure

- **The decisive comparison is missing:** fewer blocks with attack inputs, trained at 1/10 scale. Merging says how much a net *relies* on its blocks, not what a net without them would reach. That both nets rely on them alike is the best evidence we have, and it is indirect.
- One pair of nets carries the ratio of 0.9, one seed each, and the other pairs agree only roughly (0.5 to 1.1 by layout).
- Elo from loss: 25 per 1% comes from four older cases, at equal nodes, and holds within perhaps a factor of 1.5.
- Time on one Broadwell server; a machine with little shared cache may pay more for large tables, AVX-512 is not measured.
- The card's share of time is scaled from older trainers and another width.
- Public pages were read through a summarising tool; no code was opened.
- **Deviation from the rules:** the coin layout, the second seed and three of the larger layouts were dropped for the less related data, on the coordinator's word and for lack of time. The rules were committed at 12:47 UTC; their heading said 13:00 by mistake.

Tools: `scripts/diag/buckets/`; layouts from files: `--king-buckets file:PATH` in the CPU trainer (`table.rs`, tested against `kb64-a`; its row numbers are 32 bits wide now). Its `lib.rs` is shared with the CUDA trainer, which was not built or checked with this change: **do not train on the card from this branch.**


## Rules, written at 12:47 UTC on 1 January before any result of this study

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
