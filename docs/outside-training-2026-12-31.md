# Training methods outside chess: what could make one net better (31 December 2026)

Reading, plus small sums on the Mac with nets and judged positions we already had. Nothing was trained, played or built. **E** = seen in a source or measured by us; **C** = computed here; **G** = my guess. 95% ranges.

## 1. The answer

**One idea deserves card time: teach one net the average of several, but with other teachers and another target than planned.** Everything else I read is too small to see, already in place, or meant for a regime we are not in.

1. **Our "seeds" are near copies.** Every 1/10 net of the `a-s1` family starts from the same trained one-block net (`Hm1.bin`). Two seeds then differ by only 5% of their squared error; averaging them gains 1%. Nets that began from another
   start, width or head differ by 26 to 50% and gain 5 to 11% (C, section 2). The literature says the same: shuffling hardly makes different functions, another start does.
2. **So the pair planned next (plan row "What Rustduck can learn from the Monte Carlo engine": today's net and `h1024bl`) is probably the wrong one.** They share start, seed and shape. I expect a gain of 1 to 3%, not 8. Ten minutes on a CPU will tell.
3. **A teacher that passes the bar of test E exists already:** today's net and the 1/10 net `rel512c`, half and half, are **9.1% [7.3, 10.8]** closer to deep searches (C).
4. **The bar changed its unit on the way.** `teacher-1229` asked for 8% less *typical* error (rmse); test E took "8%" over but measured *squared* error. 8% in rmse is 15% squared. In the first unit the average that gained +15.3 Elo is 2% closer, and mine 4.7%.
   Neither meets the first bar, and that bar was a judgement, not a measured threshold. Games should replace it.
5. **How much of such a gain reaches one net?** Published: 18% to 84%. The low figures (18 to 50%) come from large data and small students, which is our case; the high ones from scarce data.
   For us: +15.3 free is worth **about +3 to +7 in one net at 1/10 scale**, +2 to +4 in a full one (G). With the better average, up to twice that.

## 2. Explaining the +15.3

**The arithmetic.** For squared error the gain of an average is exact, not a theory: error of the mean = mean error − weight × (1 − weight) × mean squared difference of the two nets. *Difference between the nets* is the only source of gain.

**Method (C).** 10,000 quiet positions with values from two outside engines (`m0-sample` of `net-gain-1229`), 16 of our nets evaluated in numpy from `scripts/netref.py`, each with its own scale fitted on the other half. My errors for the known nets equal that study's
(old 10.57, new 8.68, `a-s1` 10.16, `ctl-s1` 10.33). Scripts: `research/outside-training-1231/`.

| pair, half and half unless said | squared difference, % of the error | against the better net | against the mean of the two |
|---|---|---|---|
| `a-s1` + `a-s2`: two seeds, one start | **5** | −0.9 [−1.6, −0.3] | −1.3 |
| `ctl`, `q4`, `mix`: three more seed pairs | **5** each | −0.5 to −1.0 | −1.2 to −1.3 |
| `a-s1` + `ctl-s1`: another king layout, one start | 9 | −1.3 | −2.1 |
| `rel512c` + `rel256c`: other relation width, one start | 9 | −0.8 | −2.3 |
| old net + `kb64a-mix`: second half retrained on another mix | **2** | −0.5 | −0.6 |
| `h1024-rel512c` + `rel512c`: other width and start | **26** | −3.6 [−5.2, −1.9] | −6.5 |
| old net + `kb64a-full`: other head and start, same data and stages | **32** | −3.2 [−5.0, −1.4] | −8.1 |
| today's + old at 0.35 (**the +15.3**) | 50 | −5.0 [−6.7, −3.5] | −11.8 |
| **today's + `rel512c`, half and half** | 37 | **−9.1 [−10.8, −7.3]** | −9.1 |
| today's + `rel512c` + `h1024-rel512c` | – | −8.9 [−10.8, −6.5] | −10.8 |
| best weights for all 16 nets, cross-fitted | – | −10.2 | – |

- **The gain holds where it matters:** between expected scores 0.35 and 0.65 today's + `rel512c` at 0.35 gives −10.4 [−12.3, −8.3]. It is a little larger where the active rows are rare.
- **It saturates at once:** two nets give 9%, sixteen 10%. About 90% of the error is common to all our nets, whatever their start, width or inputs.
- **It is no extra knowledge.** Pure run-to-run noise with one start is worth at most about 2.5% (half the difference between seeds), some +10 Elo at 1/10 scale (G), less in a full run. The rest is each net having found other features.
- **From error to Elo:** `net-gain-1229` has 4.4 Elo a percent, scatter 9. That foretold +22 for the average that made +15.3. So **−9.1% should play about +28 ± 12, free** (G).

**Can a late, cheap stage bring it in? Probably not (C).** On 150,000 held-out positions (110,000 to fit, 40,000 to test) I asked how much of the step from today's net to the three-net mean can be written as a linear function of what today's net already computes: **6% from the 1,024 products, 7% from its small
layers in each material block.** The other 93% needs changed accumulator rows. So: train the student from its start, not only in the last low-rate stage, and do not expect a refit of the output layers to do it. (Linear only. A low-rate stage does move the rows, a little.)

**What the papers add**
| Source | Regime | Share of the ensemble's or teacher's gain kept by one small net (E) |
|---|---|---|
| [Nam and others](https://arxiv.org/abs/2206.15047) tables 6, 7 | ImageNet, ResNet-50, 2 teachers | accuracy 76.80 alone, 77.96 mean, **77.01** taught: 18%; 77.38 with subnetworks averaged at the end: 50%. In log loss 35 and 45% |
| same | small TinyImageNet, 4 teachers | 81 to 91% |
| [Kim and others](https://arxiv.org/abs/2509.14786) | language, only 200M tokens, no limit on training | 83% of an 8-net ensemble |
| [Google video ranking](https://arxiv.org/abs/2408.14678) table 2 | billions of examples, one wide sparse input, teacher 2x / 4x | 33% / 25% (AUC 77.86; 78.34 → 78.02; 78.65 → 78.06) |
| [Rec-Distill](https://arxiv.org/abs/2605.29755) table 2 | ranking, 7B teacher | 73 / 65 / 48% as the student shrinks |
| [Stanton and others](https://arxiv.org/abs/2106.05945) | images | the student does not even match the teacher on training data; the named cause is optimisation. For ensemble teachers, closer copying does help |

**The strongest reason against:** [Google's ads team](https://arxiv.org/abs/2209.05310) had our shape (huge sparse first layer, each example seen about once) and found ensembles *worse* than one net of equal cost; [Abe and others](https://arxiv.org/abs/2202.06985) find that what an ensemble gains, a larger single net gains too.
An average of two nets *is* a wider net, and width no longer pays for us. Against that: the average of 1,024 and 1,536 columns beats the 1,536 net by 3.6% although the 1,536 net beats the 1,024 one by only 5.8%, so the average finds something the extra width did not.

## 3. Ranked

Elo in one net, at fixed nodes and 1/10 scale; the clock costs nothing extra. Expected values include the chance of failure.

| # | Idea, engine | Range if it works | Expected | Odds of passing | Cost |
|---|---|---|---|---|---|
| 0 | Check the planned teacher pair; put the 8% bar in one unit | saves about 5 to 9 card-hours | – | – | 10 minutes of CPU |
| 1 | **Teacher = mean of nets with different starts, for the whole target** (Rustduck) | +4 to +14; full net +2 to +6 | **+3; full +1.5** | 30% | 1 day of work, about 3 server-hours, then 8 to 10 card-hours |
| 2 | Two-hop piece states (Rustduck, "One big bet") | +40 or more at equal nodes | +1 | 4% | one night of the card for the ceiling |
| 3 | The mean of two *independent* policy nets as teacher (Monte Carlo) | +5 to +20 | +2 | 15% | 1 CPU-hour for the ceiling, then a policy run |

### 1. One net taught by the mean of several
- **Mechanism.** The mean cancels what each net got wrong on its own; a student that learns the mean starts nearer to it. And where the teacher stands in for the game result, the largest noise in our labels goes: a net trained on results already holds their average.
- **What is new against our own tests.** The blend of 26 to 29 December (+7.0, +0.6; together +3.8 [−0.4, +8.0]) had one teacher, of the same start and shape as the control, and replaced 15 to 40% of the *score* half only. The result half stayed raw.
  Here: (a) teachers with different starts; (b) the teacher's probability replaces part W of the **whole** target, results included: `(1 − W) × (half result + half score) + W × teacher`, with W = 0.5. "Less result weight" lost 27 Elo because results hold truth the scores lack;
  this teacher learnt from the results, so that truth is not thrown away. This half overlaps idea 4 of the review of 30 December; its test for memorised results is still worth running first.
- **Why it could transfer:** 1/10 nets read each position less than once, noise is most of our loss, and the students of ranking systems, our nearest relatives, do gain.
- **Why it may not:** the student is short of room, not of data; a third surviving may be generous. The 1/10 test also leans towards a gain, since a teacher trained ten times longer gives a head start that a full run would not see.
- **Test 1, free average, no training.** Main with the mean of today's net and `rel512c` for every value, time not counted, against main: 25,000 nodes, 2,000 games (about ±9), the rules of `P35`. `rel512c` needs a second loader with relations beside the build of `mcts-lessons-1230`.
  **Bar: +20 or more, lower end above +11. Below: closed.** I give it 75%. It also tests whether 4.4 Elo a percent means anything here.
- **Test 2, one arm.** 1/10 scale in the shipped shape, against the control that is trained for the x-ray arm tonight; the three nets of section 2 as teachers, W = 0.5, own and Lc0 data alike. **Before any game:** squared error on the 10,000 judged positions at least 2% below the control's. A fifth of the teacher's
  9% is 2%; seeds differ by 0.7%. If not, closed without games. Then 8,000 games at 100k nodes (±4.3): **bar +5, lower end above 0.** A true 0 passes in 1 to 6% of tries, +5 in half, +10 in nearly all.
- **Cost.** Scoring what a 1/10 run reads, about 7.9 billion positions, with three nets: 3 to 6 h of the desktop's CPU and 48 GB if kept apart, 16 GB if the mean is stored (G; one net without relations did 2.8M positions/s in the trainer's order). Trainer: about 20 lines, off by default. Card 4 to 5 h, a second seed the same.
- **If it passes, before a full run:** the same arm with the teacher only in the first three quarters, or only on own data, is *not* worth the card. Go straight to the full net.
- **If students learn nothing from the blend:** give the teacher its own output during training and drop it afterwards. Google measured the difference on one noisy target: rmse 12.21 without teacher, 12.20 blended, 12.15 with its own output. [ExFM](https://arxiv.org/abs/2502.17494) and Rec-Distill do the same.
  One caution: the tiny-chess paper of the first review found extra training-only outputs always worse.

### 3. The Monte Carlo engine
- **Its own finding fits the arithmetic of section 2.** "One that comes to agree with the other 65% takes away the second opinion" (−37 Elo) is the same formula: lower error of its own, less difference, a worse mean. Rule for the next correction net: **choose it by the error of the mix, not by its own.** Costs nothing.
- **Policy.** Training and held-out loss are equal (2.17), so the net is short of room. That argues *against* a gain by teaching. Ceiling, about an hour: the held-out loss of the mean of two existing policy nets that did *not* start from each other. **Go on only if it is 0.03 lower or more** (0.01 is about 7 Elo by its notes, a third survives).
  If all its nets are continuations of one, skip it: the average will gain next to nothing.

## 4. One big bet

**Tell the net what state each piece is in, not only who attacks whom.** (4% for a leap of 40 Elo or more, 10% for anything useful.)

- **What is missing.** On Lc0's positions the 191-million-weight Leela net, without search, has an rmse of 0.049 where ours has 0.072 to 0.075 (E, `transformer-plan-1229`): **less than half our squared error is really unavoidable** (C). Averaging our nets removes only 10%, better labels nothing (+0.3), more inputs
  of the first order help most (+80 at equal nodes). So the missing part is something our *form* cannot say. Our net adds up all relations of the board in one sum. It knows that a knight guards two squares and that a rook pins it, but not cheaply that it is **the same knight**.
- **The new ability.** Each piece gets one of a few *learned* states (8, say) from a small table sum over its own relations. The state then selects the piece's row in the accumulator. A state changes only when the piece's relations change, so it can be updated move by move: two steps of reasoning in a net that is still a sum of rows.
  The states would be learned by the usual straight-through trick for discrete codes.
- **Known relatives.** [VQGraph](https://arxiv.org/abs/2308.02117) turns the neighbourhood of a node into a learned code and hands it to a net that no longer sees the graph; [Rapfi](https://arxiv.org/abs/2503.13178) looks up learned codes of lines in Gomoku, where the patterns can be listed in full. I have not found learned piece states in an incrementally updated chess net; my search was short.
- **Against it.** Our `wide` inputs, a hand-made first-order state (cheapest attacker, defence), added nothing on top of the relations in small nets (6.0% against 5.6 to 6.1%). The bound is a transformer's, with 2,000 times our cost. An evaluation changes about 12 relations, so perhaps 6 states would be recomputed: +30 to 50% time a node, 30 to 45 Elo (G).
  Input discovery by residuals is closed: it could not rank inputs. This test ranks *depth*, with one and the same input, and has a built-in known answer.
- **Ceiling test, one night of the card, no engine code.** On our own and Lc0's stored scores train four small nets in floating point with equal weights and equal steps: messages passed along the present relations for **0, 1, 2 and 3 rounds**, then a sum. No cost limit, no codes, no speed.
  Round 1 against round 0 must show the known gain of the relations, or the test is broken. **Go on only if round 2 removes at least 10% more squared error on the judged positions than round 1** (about 40 Elo by the rough rate, the price of the time). Under 5%: closed. Codes of 8 states can only lose from there.
- **First free sign, tonight:** the x-ray arm (sliders through one blocker) is a hand-made piece of exactly this second step. **If it stays under +8, do not run the ceiling test.**

## 5. What looked good and is not

| Idea | What the source says (E) | Why not here |
|---|---|---|
| Muon, SOAP, Shampoo | Tuned fairly, at most 1.4 times faster than AdamW at 0.1B weights, 1.1 at 1.2B ([Wen](https://arxiv.org/abs/2509.02046)); Shampoo 28% faster over eight tasks ([AlgoPerf](https://arxiv.org/abs/2502.15015)) | They act on dense matrices. Ours are under 1% of the weights; [MuonRec](https://arxiv.org/abs/2603.00416) and Google keep the table on Adam or AdaGrad. A refit of our last layer was worth +0.1 Elo: it has converged |
| Schedule-free training | 8% faster in AlgoPerf's self-tuning class; recommender accuracy 0.7915 against 0.7906 ([Defazio](https://arxiv.org/abs/2405.15682)) | Saves the choice of schedule. We know our length in advance, and it needs a weight average, which gained us 0.00001 |
| Another schedule | Linear to zero beats decay to a tenth ([Bergsma](https://arxiv.org/abs/2502.15938)) | We already end at 1/200, then two lower stages. Peak rate doubled +4.3 ± 10.6; `lr-hold` rejected |
| Averages of weights, soups, PAPA, WASH | [PAPA](https://arxiv.org/abs/2304.03094) lifts the mean net by up to 1.6 points on ImageNet; ensembles stay better; "small for fine-tuning" | Nets of one start: nothing to gain (2 to 5% apart). Nets of different starts: they do not average without matching neurons, [reliable only when very wide](https://arxiv.org/abs/2209.04836). Training several at once multiplies card time |
| Rare rows: own rates, shrinkage by frequency | Row norm budgets cure the second-pass collapse ([Li, Lyu](https://arxiv.org/abs/2511.06374)); rare rows should keep their rate when the batch grows ([CowClip](https://arxiv.org/abs/2204.06240)) | **Checked (C):** the rarest half of our relation rows makes 0.3% of the hits. Ten times the training helps positions with rare rows no more (−4.9 to −6.1%) than the average (−5.9%). They are not starved |
| Resetting the table each pass ([MEDA](https://arxiv.org/abs/2407.01607)) | Turns a second pass from a loss into a gain | A full run of ours has no spare passes to rebuild 89M weights |
| Dormant units, regrowth ([ReDo](https://arxiv.org/abs/2302.12902)) | Grows with changing targets in reinforcement learning | **Checked (C):** of 1,024 columns none is idle over 150,000 positions, one is on in under 1%. The mean is on in 33% |
| Growing nets, warm starts | A warm start generalises worse ([Ash, Adams](https://arxiv.org/abs/1910.08475)) | We warm-start only the one-block net. Its real price is another: all seeds agree (section 2) |
| µP, transfer from small to large | Settings carry over across width ([Yang](https://arxiv.org/abs/2203.03466)); embedding rate should not depend on width ([Everett](https://arxiv.org/abs/2407.05872)); rankings hold when the run gets 8 times longer, if settings were tuned near the right length ([Semenov](https://arxiv.org/abs/2509.01440)) | Our 1/10 scale shortens the run, not the width. Useful as support: a schedule stretched with the run is fine |
| Training for rounding, low bits | Weights flicker between two steps in 4-bit nets ([Nagel](https://arxiv.org/abs/2203.11086)) | We train on the grid already; rounding costs about 0.2 Elo in the last layer |
| Bins in place of a number | Up to 2x in reinforcement learning ([Farebrother](https://arxiv.org/abs/2403.03950)) | Shown for moving targets and big nets. Many outputs at every node |
| Predicting several steps ahead as an extra target | Helps large models on code; small ones came out worse than the baseline ([Gloeckle](https://arxiv.org/abs/2404.19737)) | We are the small one |
| Lookup memory for fixed patterns | Large gains in language ([Engram](https://arxiv.org/abs/2601.07372)) | Closed here: tables of pawns, material and kings explain 0.6% of our error, 379M stored positions 1.1% |
| Co-distillation | Copies teach each other in one run; its authors expect little over ordinary distillation ([Anil](https://arxiv.org/abs/1804.03235)) | Several nets on one card for no more than idea 1 |

## 6. What to do, in order

1. When `h1024bl` is out: its difference from today's net on the judged positions (`an.py`, minutes). My forecast: 4 to 12% of the error, the mean 1 to 3% better than the better one. If it is under 15%, it is no partner for a teacher.
2. In plan and rules write "squared error" or "rmse" beside every percentage. A teacher is judged by the free match (test 1), not by 8%.
3. Test 1, then test 2 after the x-ray arm. If the x-ray arm passes, that net has the better inputs: use it as one of the teachers.
4. For future seeds of a recipe that is *close*, consider a second start: two seeds from one start say little about the spread between full nets. It also makes a teacher as a by-product.
   For *comparing* two recipes one start remains right: it removes noise.

## 7. Read

How far: I downloaded about 60 papers as full text and read, by searching the text, the passages on our questions in the 40 linked here; **none from cover to cover**. VQGraph: abstract and introduction. Rapfi: through the first review. LoopFM: abstract, introduction. Everything else quoted was seen in the source's own text or table.

Not linked above, or worth a second word:

- [Fort and others, loss landscapes](https://arxiv.org/abs/1912.02757): checkpoints of one run agree, other starts do not. Images. The best explanation of our table.
- [Frankle and others, linear connectivity](https://arxiv.org/abs/1912.05671): the outcome is fixed early in training; later shuffling stays in one valley. Images.
- [Allen-Zhu and Li](https://arxiv.org/abs/2012.09816): ensembles help because each net finds only some of the useful features, and one net can be taught them. A theorem about image-like data; its student has room to spare, ours has not.
- [Theisen and others](https://arxiv.org/abs/2305.12313): the gain follows the ratio of difference to error, larger for nets that do not fit their data fully (ours). For majority votes; for squared error it is plain algebra.
- [Chirkova and others](https://arxiv.org/abs/2005.07292), [Kondratyuk and others](https://arxiv.org/abs/2005.00570): several middling nets can beat one wide net of equal weights. Not for tiny ones, and two accumulators cost us double.
- [LoopFM](https://arxiv.org/abs/2605.29280): the share kept falls as the teacher grows; feeding the teacher's inner numbers doubles it. Those are keyed by user and looked up; we have no key (section 5, memory).
- [Kunstner and others](https://arxiv.org/abs/2402.19449): Adam beats plain descent because of rare classes. A reason to leave our table on Adam.
- [Power lines](https://arxiv.org/abs/2505.13738): how weight decay and batch size scale. Our decay is off by default and our data plentiful.
- [Hägele and others](https://arxiv.org/abs/2405.18392): a constant rate plus short cool-downs allows one run to be judged at many lengths. Good for scaling studies, not for a better net.
- [Unified embeddings](https://arxiv.org/abs/2305.12102): one table shared by all features. Saves memory, which is not our limit.

## 8. Where I am unsure

- **The judged-position measure misleads between shapes.** It puts the old shipped net 10% *behind* `kb64a-full`, which it beat by 11.9 Elo on the clock; validation loss had it right. A 16-wide head without linear output seems to be penalised. Idea 1 therefore has a free match before the card.
- "Different start" is never alone in our nets: width or head changes with it. What makes the difference could be the head, and I did not trace what the one-block nets themselves started from. The clean pair, one shape and two starts, does not exist.
- Whether today's 1/10 nets stay useful partners for a full net that is itself taught by them. After one round the partners are used up, and new ones need new starts.
- The survival figures come from fields with other losses. A fifth to a third is a choice, not a measurement.
- 0.049 for Leela's net and our 0.072 come from the same study design but samples of 2,000 and 3,968 positions.
