# Ceiling test: does a net that knows the state of each piece see more? (31 December 2026)

Owner's choice for the first card night for big ideas. Idea and reasons: section 4 of `docs/outside-training-2026-12-31.md` (branch `outside-training-1231`). **Everything below was written before any result.**
Offline measuring code: PyTorch in its own folder on the desktop. Nothing here touches the engine.

## What a round is (changed from the first design)

The first design had 0, 1, 2, 3 rounds of messages, "then a sum", and asked for round 2 over round 1. That leaves open whether a piece thinks about what it received *before* the sum, and this is the whole bet.
If it does so in round 1, then round 1 already *is* the idea, and "round 2 over round 1" would test something nobody can build. So the rounds count which facts can meet:

| arm | what enters the accumulator | what can meet |
|---|---|---|
| `r0` | a row for each piece | – |
| `r1` | + a row for each relation (75,040, as shipped) | nothing: each relation alone. **Today's net** |
| `r2` | + for each piece a state summed from its own relations, through a small layer, then summed over the pieces | **two relations of one piece**: pinned *and* guarding. **The bet** |
| `r3` | + the states sent once more along the relations, a second small layer | the state of my neighbour: my guard is pinned. Beyond what codes from own relations can do |
| `mix` | `r2`, but the relations are dealt out at random among the pieces of the board | the same sizes, depth, tables and number of messages a piece; the wrong ones meet. **The control** |
| `code8` | `r1` + each piece picks one of 8 rows for its kind and square, by the largest of 8 sums over its own relations | **What an engine could update.** Straight-through: one row forward, the gradient of the mixture backward |

- **Why this control.** Two others were considered. A layer that sees each relation alone, or only the piece itself, collapses into one more table row: it *is* `r1`, whatever its size. Exchanging whole pieces would leave each piece's relations together.
  So single relations are dealt out, by a shuffle that depends on the position alone. If `mix` gains over `r1`, that is what mere size and depth buy.
- The head is the engine's kind (products of halves, 8 sets of small layers 16-32-1) and can already multiply *sums*. `r2` must beat that.
- Sizes: accumulator 512, all of it reached by relations (shipped 1,024 and 512); states 128 wide, small layer 256. Weights about 13M, 51M, 74M, 74M, 74M, 57M.
  A king's own square chooses among 32 sets of piece rows. The states see it too, so a piece can tell that the attacker stands in line with its king. Pins to other pieces are seen only as far as relations tell.

## Data, steps, seeds

- The production control's data and mix (own and Lc0), through the trainer's own stream (stride 4, buffer 64M, contradictory records skipped), target half result, half score. **Left out:** the 36,065 judged positions and all positions of val-g13, val-g19 and T80 March 2024.
- All arms of a seed train **side by side on the same batches** (16,384), same start for shared weights, same rate (1e-3 to 1e-5). So no arm has luckier data.
- Seed 1: all six. Seed 2: another start and another order of the data, `r1 r2 mix code8`. No second seed if the upper 95% end of `r2`'s gain (over `r1` or `mix`) is under 5%.
- Steps are set from the speed measured on the card at the start, so that both seeds fit in 8 hours. **Guess: 300 to 600 million positions an arm** (at least 150M, else `r3` goes, else the run stops).

## Bars

Measure: squared error on the 10,000 quiet judged positions of `net-gain-1229` (M0), each net with its own scale, both seeds together. "Over" = under the other's error, in percent.

1. **The test works:** `r1` at least 8% over `r0`, lower end 4 or more (known: 15% in 1/10-scale nets, +80 Elo). And the planted effect is found (below). Otherwise BROKEN, no verdict.
2. **Closed:** `r2` under 5% over `r1` *or* over `mix`.
3. **Ceiling passed:** `r2` at least 10% over **both**, lower ends 5 or more.
4. **Codes pass:** `code8` at least 7% over `r1`, lower end 4 or more.
5. **GO = 3 and 4.** 3 without 4: the knowledge is there, 8 states do not carry it; no engine work. Between 5 and 10%: no engine work; one 1/10-scale net only if `code8` reaches its 7%.

GO means one 1/10-scale net with codes in the real trainer, not engine work. A wrong GO costs half a night of the card.

**Why not simply 10% for round 2, as first proposed.** 1% of M0 is worth about 4.4 Elo at equal nodes, give or take 16 for a pair of nets. So 10% is about +44, and a doubling of time costs 76: 44 Elo pay for 49% more time a node. The states were guessed at 30 to 50%.
A ceiling of 10% alone would only break even *if nothing were lost on the way*. So the buildable arm has a bar of its own: 7% is about +31, which pays for 33% more time.
Cost, better guess: the through-blocker inputs took +19% a node, half for finding, half for 4.5 changed rows. Here the finding is there already; each changed relation adds 8 bytes to two pieces, and a piece whose code flips costs two rows. The run counts these flips in stored games (`churn`) and prints a price.

**Not used as a bar:** the 31,446 search nodes of the same study (M1). Nets that learn what captures are worth win there and lose games (−64 in test 219). M1 serves the breakdown only.

## Planted effect

Real positions and real targets, plus 0.05 for each attacked piece that also guards one of its own, own minus other's. Only two relations of one piece together tell it, though their sums tell part. `r1`, `r2`, `mix` are trained briefly with and without it.
*Share found* = 1 − (extra error with it ÷ its variance), on 300,000 held-out positions. **`r2` must find at least 0.10 more than `r1` and than `mix`**, or the night stops.
`toy.py` asks the same with nothing else to learn, for three known quantities (one relation; two of one piece; the neighbour's relation).

## Where the gain should sit

Kinds of position, fixed in `prep.py`: a pinned guard; a piece that is the only guard of two attacked ones; a guard that itself hangs; any pin; anything hanging; calm. If the bet is right, `r2` gains more in the first three than in calm ones. If the gain sits in calm positions only, a GO needs a second look before the card is used again.

## Noise

- *Positions:* about ±2.5% (95%) for the gain between two nets on M0.
- *Seeds:* two nets of ours with one start differ by about 0.7% in error; with different starts it was never measured. Seed 2 changes start and data order; each gain is printed for both seeds. Two seeds give a hint of the spread, no more: a verdict that only one of them carries should be read as "between".

## What this can and cannot show

- It can show that a second step adds knowledge a sum of single relations lacks, at small size and on 1/15 to 1/25 of what a 1/10-scale net sees.
- It **overstates** what a full net would gain: small and briefly trained nets profit more from anything that thinks for them. The known 15% for relations is the yardstick: if `r1` gains 30% over `r0` here, halve the rest too. The analysis prints that.
- It **understates** if states need long training. Errors at a quarter, half and three quarters are kept (`curve-s1.json`): a gain that still grows at the end speaks for one longer run.
- No games, no clock. A gain in error is not a gain in Elo until a match says so.

## Files and how to start

`feed/` stored positions to arrays (Rust, on the trainer's stream); `net.py` the arms; `prep.py` judged positions and kinds; `run.py` the night; `analyse.py` the verdict; `check.py`, `rows/`, `toy.py` checks; `run.sh`, `arm.sh`.

```bash
cd ~/agent-runs/piece-states
DRY=1 bash src/research/piece-states-1231/run.sh                                                       # pins, disk, data sizes, all CPU checks, a rehearsal in small
nohup setsid bash src/research/piece-states-1231/arm.sh > arm.out 2>&1 < /dev/null &                     # waits for the narrower net to end, then takes its turn
```

`arm.sh 6` gives it 6 hours. Log `run.log`, last line `PIECE_END`; verdict in `verdict.txt`. To stop: kill the `run.py` process; `run.sh` then writes the last lines. Started again it goes on from the last checkpoint.
Stops by itself: a changed file, disk under 25 GB, card and CPU disagree, a loss that runs away, no planted effect, relations without gain at half way, 40 minutes without a log line, two hours over time.
PyTorch 2.7.1 for CUDA 12.6 is the version used: its builds still carry the kernels for this card (`sm_60`), those for 12.8 do not. It lies on the overflow drive (5 GB), as do checkpoints and nets.
