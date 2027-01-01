# Ceiling test: does a net that knows the state of each piece see more? (31 December 2026)

Owner's choice for the first card night for big ideas. Idea and reasons: section 4 of `docs/outside-training-2026-12-31.md` (branch `outside-training-1231`). **Everything below was written before any result.** (Same day, before any result: arm `small` and the second yardstick added, squared error no longer read as Elo.)
Offline measuring code: PyTorch in its own folder on the desktop. Nothing here touches the engine.

## What a round is (changed from the first design)

The first design had 0, 1, 2, 3 rounds of messages, "then a sum", and asked for round 2 over round 1. That leaves open whether a piece thinks about what it received *before* the sum, and this is the whole bet.
If it does so in round 1, then round 1 already *is* the idea, and "round 2 over round 1" would test something nobody can build. So the rounds count which facts can meet:

| arm | what enters the accumulator | what can meet |
|---|---|---|
| `r0` | a row for each piece | – |
| `r1` | + a row for each relation (75,040, as shipped) | nothing: each relation alone. **Today's net** |
| `r2` | + for each piece a state summed from its own relations, through a small layer, then summed over the pieces, into the accumulator and also straight into the 16-wide layer | **two relations of one piece**: pinned *and* guarding. **The bet** |
| `r3` | + the states sent once more along the relations, a second small layer | the state of my neighbour: my guard is pinned. Beyond what codes from own relations can do |
| `mix` | `r2`, but the relations are dealt out at random among the pieces of the board | the same sizes, depth, tables and number of messages a piece; the wrong ones meet. **The control** |
| `small` | `r1` + each piece sums 32 numbers from its own relations (rows without the attacker's square), one 32 → 32 layer for its kind, summed over own and enemy pieces, straight into the 16-wide layer | **Buildable, no codes:** only touched pieces are redone. From `docs/outside-instant-2026-12-31.md` (branch `bet-instant-1231`), +7 to 10% time by its count, allow 15% |
| `code8` | `r1` + each piece picks one of 8 rows for its kind and square, by the largest of 8 sums over its own relations | **Buildable, codes.** Straight-through: one row forward, the gradient of the mixture backward. In training like relations and like pieces share a part of their rows |

- **Why this control.** Two others were considered. A layer that sees each relation alone, or only the piece itself, collapses into one more table row: it *is* `r1`, whatever its size. Exchanging whole pieces would leave each piece's relations together.
  So single relations are dealt out, by a shuffle that depends on the position alone. If `mix` gains over `r1`, that is what mere size and depth buy.
- In every arm with relations, rows that differ only in the attacker's square share a part (training only, it adds into the full table). Without it `small`, which has only such short rows, would gain by learning faster, not by knowing more.
- The head is the engine's kind (products of halves, 8 sets of small layers 16-32-1) and can already multiply *sums*. `r2` must beat that.
- Sizes: accumulator 512, all of it reached by relations (shipped 1,024 and 512); states 128 wide, small layer 256. Weights in millions, about: `r0` 13, `r1` 55, `mix` and `r2` 80, `r3` 81, `small` 57, `code8` 60.
  `small` and `code8` are in floating point here; rounding comes later.
  A king's own square chooses among 32 sets of piece rows. The states see it too, so a piece can tell that the attacker stands in line with its king. Pins to other pieces are seen only as far as relations tell.

## Data, steps, seeds

- The production control's data and mix (own and Lc0), through the trainer's own stream (stride 4, buffer 64M, contradictory records skipped), target half result, half score. **Left out:** the 36,065 judged positions and all positions of val-g13, val-g19 and T80 March 2024. That is about 5% of the stream, no sign of a leak: they are the openings that Lc0's games share and endings with three to five pieces.
- Arms train **one after another**, but all arms of a seed see the **same batches** (16,384) in the same order and steps, with the same start for shared weights and the same rate (5e-4 to 1e-5): the feeder's order depends on the seed alone. So no arm has luckier data. (Four at once did not fit on the card in the first try, 31 December 21:33.)
  An arm whose peak passes 80% of the free memory gets each batch in 2, 4 ... parts with the gradients added up: the same step.
- **Warm start:** all arms of a seed start from one net of pieces only (a third of the steps, data of its own); what each arm adds starts at zero, so at step 0 **every arm is exactly the same net** (checked). Found in rehearsal: from nothing, every arm with relations is *worse* than pieces alone for the first millions of positions, because its many rows all learn at once. The production nets with relations start the same way.
- **Order.** First night: plant, then seed 1 `r0 r1 mix r2 small code8`. Second night: seed 2 (other start, other order of the data) `r1 mix r2 small code8`, last `r3`. What is missing is taken up when the run is started again, with the same number of steps.
  If, once `r2` is trained, the upper 95% end of `r2`'s gain over `r1` or `mix` is under 5% and it no longer grows, `code8` and `r3` are dropped. `small` is trained all the same (it beat `r2` in the toy), and gets its second seed, with `r1 mix r2` beside it, if its upper end still reaches its 7%.
- Steps are set from the speed measured on the card, so that the first night fits the hours given (under 150M positions an arm the run stops). Measured in the first try, ms a step: `r0` 30, `r1` 54, `mix` 169, `r2` 166, `small` 105, `code8` 118, `r3` 352.
  That gives about **32,000 steps, 530M positions an arm**, in a first night of 8 hours: plant 1.4 h, `r0` 0.3, `r1` 0.6, `mix` 1.7, `r2` 1.6, `small` 1.0, `code8` 1.2. The second night about 6 h, with `r3` 9. Both seeds in one night would leave 285M each: too thin, so two nights.

## Two yardsticks

| | M0: 10,000 quiet positions, judged by deep searches of two outside engines | V: 900,000 held-out stored positions (g13, g19, Lc0 March 2024), the training target |
|---|---|---|
| shows | closeness to what is true in the position; the relations' step was 15% | what training aims at, with little noise; the relations' step was about 3.4% |
| cannot show | playing strength. Relations −15% gave +80 Elo, the net after the old one −18% gave +56, but a mean of two nets −9% gave +14.9 [+6.0, +23.9] and one of −4% +15.3 [+6.6, +24.0] | the same; most of it is the noise of game results, so percentages look small. It can be won by learning our labels' habits |

**Neither is turned into Elo here.** The rough 4.4 Elo a percent does not hold between kinds of change. As the one honest unit the analysis prints each gain *as a share of the step from pieces to relations*, measured in the same nets.
**Both must agree in sign:** `r2` over `r1` and over `mix`, and a buildable arm over `r1`, must also gain in V with the lower end above 0.

M1, the squared error at 31,446 search nodes, serves the breakdown only: nets that learn what captures are worth win there and lose games (−64 in test 219).

## Bars

"Over" = less squared error on M0 than the other, in percent, own scale for each net, the seeds that are there taken together.

1. **The test works:** `r1` at least 8% over `r0`, lower end 4 or more (known: 15% in 1/10-scale nets). Otherwise BROKEN, no verdict.
2. **Closed:** `r2` under 5% over `r1` *or* over `mix`, the planted effect was found (below), and the gain does not still grow.
   **Still growing** (blocks CLOSED, for `r2` or `small`): the gain on M0 over the better of `r1` and `mix`, seeds averaged, is above 0 at the end, larger at three quarters than at half, larger again at the end, and up by 1.5 points or more since half way. Then the verdict is "second night": `r1 mix r2 small` with twice the steps. The marks are a quarter, half, three quarters, end.
   **One seed** (after the first night) can only say BROKEN, STILL GROWING, or CLOSED if the upper 95% end of `r2`'s gain over `r1` or `mix` is under 5% as well; never GO. Everything else is "second night". GO names only arms with two seeds.
   If `small` reaches its own bar while `r2` fails, the verdict stays CLOSED for the states but says so: `r2` was then no ceiling.
3. **Ceiling passed:** `r2` at least 10% over **both**, lower ends 5 or more.
4. **`small` passes:** 7% over `r1`, lower end 4 or more, and 5% over `mix`. **`code8` passes:** 7% over `r1`, lower end 4 or more.
5. **GO = 3 and one of 4.** Then the play test below, nothing else yet. 3 with neither: no engine work. Between 5 and 10%: the play test only, `r2` or a buildable arm that reached its bar.

**Why these numbers, now that a percent has no fixed price.** 10% is two thirds of the step that relations brought, and more than the 9% that a mere mean of two nets reaches without knowing anything new. Below 5% the change is no larger than averaging or another width gives.
The first proposal, 10% for round 2 alone, stays as the ceiling's bar, but says nothing about a net one can build; so both buildable arms have a bar of their own.
The price is known better than the gain: at 76 Elo a doubling, +15% time a node costs 15 Elo, +33% 31, +50% 44. The run counts, in stored games, how many pieces a move touches and how many codes flip; the cost can be calculated from that.

## After a pass: judged by play, before any real trainer work

A slow engine at **fixed nodes**, which needs no fast code: Rustduck with one switch that takes the static value from a net file of this test, calculated anew in floating point at each evaluation, multiplied by the net's fitted scale so that pruning margins mean the same.
`r2` (and `small`, `code8`) against `r1`, and **`mix` against `r1`** as the control.

- *Cost (calculated, not measured):* about 5 µs an evaluation for `r1`, 8 for `small`, 50 to 60 for `r2`. At 25,000 nodes a move a game takes one to two minutes of one thread; 2,000 games of `r2` about 50 thread-hours, a bit over an hour of our servers, `small` a quarter of that. Work: about half a day (export, a plain forward pass in Rust, a check of 10,000 values against PyTorch).
- *Precision:* ±9 Elo at 2,000 games. **Bar: `r2` +30 or more over `r1`, lower end above +15, and `mix` at most half of it; for `small` or `code8` +25.** Under that: closed, whatever the errors said.
- *Can show:* whether the knowledge plays, at equal nodes, in small nets. *Cannot:* whether it still does beside 1,024 columns and ten times the training, nor its time. Those are the 1/10-scale net's and the clock's to say.

## Planted effect

Real positions and real targets, plus 0.05 for each attacked piece that also guards one of its own, own minus other's. Only two relations of one piece together tell it, though their sums tell part. `r1`, `r2`, `mix` are trained with and without it, 6,000 steps each from the warm start (98M positions, about an hour in all).
*Share found* = 1 − (extra error with it ÷ its variance), on 300,000 held-out positions. **`r2` must find at least 0.10 more than `r1` and than `mix`**, or a result under the bars counts as NO VERDICT, not as closed (then the plant is repeated twice as long, if at least 3 hours are left). A gain that *is* seen needs no such proof.
`toy.py` asks the same with nothing else to learn, for three known quantities (one relation; two of one piece; the neighbour's relation).

## Where the gain should sit

Kinds of position, fixed in `prep.py`: a pinned guard; a piece that is the only guard of two attacked ones; a guard that itself hangs; any pin; anything hanging; calm. If the bet is right, `r2` gains more in the first three than in calm ones. If the gain sits in calm positions only, a GO needs a second look before the card is used again.

## Noise

- *Positions:* about ±2.5% (95%) for the gain between two nets on M0; far less in V.
- *Seeds:* two nets of ours with one start differ by about 0.7% in error; with different starts it was never measured. Seed 2 changes start and data order; each gain is printed for both seeds. Two seeds give a hint of the spread, no more: a verdict that only one of them carries should be read as "between".

## What this can and cannot show

- It can show that a second step adds knowledge a sum of single relations lacks, at small size and on 1/15 to 1/25 of what a 1/10-scale net sees.
- It **overstates** what a full net would gain: small and briefly trained nets profit more from anything that thinks for them. If `r1` gains 30% over `r0` here and not the known 15%, halve the rest too; hence the shares.
- It **understates** if states need long training. Errors at a quarter, half, three quarters and the end are kept (`curve-*.json`); the rule "still growing" above uses them.
- No games, no clock. A gain in error is not a gain in Elo until the play test says so.

## Known before the night (rehearsals on two CPU threads, 31 December)

- **Toy, nothing else to learn** (share of the variance explained, small nets, 1.5M positions):

  | known quantity | r1 | mix | r2 | small | code8 | r3 |
  |---|---|---|---|---|---|---|
  | two relations of one piece | 0.76 | 0.75 | **0.91** | **0.94** | **0.86** | 0.99 |
  | the neighbour's relation too | 0.61 | 0.62 | 0.69 | 0.67 | 0.63 | **0.98** |

  Each arm finds what it should and the control gains nothing. (Run before the zero starts and the warm start.) The toy also repaired two arms: codes learned nothing until like relations shared a part, and `r2` lay behind `small` until it too had the straight way into the 16-wide layer.
- **Real targets**, accumulator 128, warm start of 12M positions, then 12M more, one seed: `r1` **9.4%** over `r0` on M0, 4.0% in V, so the known gain shows early. `mix` −1.1% and `r2` **−1.1%** against `r1`, `code8` −2.1%, `small` −3.9%.
  So at 1/20 to 1/50 of the night's length and a quarter of its width the bet shows **nothing yet**. **This run was unfair to the larger arms, as an independent review found:** their new parts started at random and wrecked the warm start. Error on M0 in its test at step 0: `r1` 37.5, `r2` 45.6, `small` 59.9. With zero starts all began at 37.5, and at step 320 `r2` had 31.28 and `small` 31.36, level with `r1` or ahead (31.35), where they had been behind (31.88, 32.80). That probably explains the lag. The starts are mended; the run was not repeated. No bar was changed.
- **Plant**, 4M positions without a warm start: share found `r1` 0.63, `r2` 0.72, `mix` 0.41: short of its bar. With the noise taken out and equal starts (`toyplant.py`, accumulator 128, batches of 2,048), `r2` leads by 0.081 after 1,500 steps, **0.143 after 6,000** at twice the rate (`r1` 0.644, `mix` 0.644, `r2` 0.787; highest lead 0.168 half way). So the night takes 6,000 steps, of eight times the batch. The room over 0.10 is modest, and a wider accumulator may let `r1` find more of it by itself; only a negative verdict needs it.
- A move touches 4.5 to 5 pieces and changes 5.3 to 5.8 relations in each view, in stored games.

- **The card test of 1 January** stopped because `r3`'s loss rose from 0.075 to 0.217 in its second step. The CPU gives the same numbers (0.0751, 0.2170, 0.1681 ... 0.1063 at step 12), `r2` a milder form (0.156, then 0.071). Cause: that test starts from random weights at the full rate at once.
  The night starts from a trained pieces-only net and raises the rate over 1% of the steps. So the run-away rule is off in the memory test only and unchanged in the night; the card test now also compares single steps with the CPU's (`steps.py`, at most 5% apart).

## Files and how to start

`feed/` stored positions to arrays (Rust, on the trainer's stream); `net.py` the arms; `prep.py` judged positions and kinds; `run.py` the night; `analyse.py` the verdict; `check.py`, `rows/`, `toy.py` and `toyplant.py` checks; `run.sh`, `arm.sh`.

```bash
cd ~/agent-runs/piece-states
DRY=1 bash src/research/piece-states-1231/run.sh                                                       # pins, disk, data sizes, all CPU checks, a rehearsal in small
nohup setsid bash src/research/piece-states-1231/arm.sh > arm.out 2>&1 < /dev/null &                     # takes its turn: turn.sh waits for the card
# or behind a given job:   arm.sh "$HOME/agent-runs/JOB/run.log JOB_END$|NOT STARTED"                     # first waits for that last line of its log
# before that, 3 minutes on the card: every arm at full size to its peak memory, the two largest also with checkpoint and held-out values
~/agent-runs/gpu-search/turn.sh piece-memory now env CARDTEST=1 bash ~/agent-runs/piece-states/src/research/piece-states-1231/run.sh      # cardtest.log ends with CARDTEST_OK
```

`HRS=6` before `bash` gives it 6 hours. Log `run.log`, last line `PIECE_END`; verdict in `verdict.txt`. To stop: kill the `run.py` process; `run.sh` then writes the last lines. Started again it goes on from the last checkpoint.
Stops by itself: a changed file, disk under 25 GB, card and CPU disagree, a loss that runs away, relations without gain at half way, 40 minutes without a log line, two hours over time (`run.sh`).
PyTorch 2.7.1 for CUDA 12.6 is the version used: its builds still carry the kernels for this card (`sm_60`), those for 12.8 do not. It lies on the overflow drive (5 GB), as do checkpoints and nets.
The first minutes compare the card with the CPU for every arm and stop if they differ; on 31 December they agreed (values to 2e-7).

## Result of the first night (1 January 2027, 592M positions an arm, one seed; `verdict-night1.txt`)

**By the rule: NO VERDICT. In effect: a small gain, far under the bar, so no second night is planned.**

| over `r1` | M0 | V | bar on M0 |
|---|---|---|---|
| `r2`, the bet | +1.5% [0.0, 2.9] | +0.65% [0.56, 0.73] | 10%, closed under 5% |
| `mix`, the control | -0.2% [-1.1, 0.8] | +0.04% [-0.02, 0.09] | |
| `small`, buildable | +1.1% [-0.2, 2.4] | +0.44% [0.36, 0.53] | 7% |

- The test sees relations: `r1` over `r0` +19.4% [16.8, 22.2].
- The gain is probably real (the control gains nothing, V agrees) but is about a tenth of the relations' step.
- CLOSED is not allowed because the planted effect missed its bar: shares found `r1` 0.79, `mix` 0.80, `r2` 0.88, a lead of 0.085 where 0.10 was asked. `r1` alone finds most of it, as feared above, so little room was left.
- `code8`, `r3` and seed 2 were not trained, by the rule. Intervals hold positions only, not seeds.
- Decision after the result, not a registered rule: the plant is not repeated (2.6 card-hours), since finding it would only turn "no verdict" into "closed".
