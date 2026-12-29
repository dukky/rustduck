# Should we train a medium transformer of our own? (29 Dec 2026)

Planning only: nothing was trained, played or timed for this note. "Guess" marks figures without a measurement behind them.

## Answer

**Not now.** No use we can name is likely to repay it in Elo. The least bad use for Rustduck is a **teacher for our own self-play positions**, and that rests on a question
a cheap test can answer first **without any transformer**: does a better teacher net make a better student? The first stage below does that in about 7 hours of the GTX 1080 Ti.

- If it passes, the smallest teacher likely to beat the labels we already have is about **20 million weights**: roughly $80 to train and $26 to $73 to score with, by calculation.
- 5 million weights probably does not beat our stored labels; 60 million costs hundreds of dollars.
- For comparison, this morning's ordinary net cost about $4.50 and gained +24.7 [+16.3, +33.2] at 60+0.6.

## 1. The uses

Elo figures for untested uses are guesses, for a full-size net in long games.

| use | expected Elo | why | cheapest test before any transformer |
|---|---|---|---|
| (a) teacher, one score | 0 to +5, centre +1 | see below | a better net of ours as teacher (stage 1) |
| (b) teacher, richer targets | 0 to +4, centre +1 | see below | win/draw/loss targets from the Lc0 records we hold, no teacher needed |
| (c) player in our Monte Carlo engine | 0 for Rustduck. For that engine: well below today's on a CPU or the 1080 Ti; about −100 to +150 on a 5090 | see below | today's engine against itself with 1/60 of the simulations |
| (d) finder of positions | 0 to +3 over a plain rule | our tactical positions are already defined by a rule (not in check, a capture or promotion that gains or holds material) | choose by that rule, train a 1/10 net |
| (e) briefing, move ordering in alpha-beta | closed | plan.md, 28 Dec and earlier | none |
| (f) added: a stronger or averaged net of our own kind as teacher | 0 to +6, centre +2 | same mechanism as (a), scored on a CPU in hours | this is stage 1 |
| (g) added: a learning project for its own sake | none claimed | a small one is a fair hobby project in engine-learning | owner's taste, not an Elo case |

### (a) Would our transformer teach better than Leela's BT4?

On Lc0's positions, **no; there is no good answer**. BT4 has 191 million weights and far more training than we can buy. What was measured (branches `bt4-labels-1227`, `rescore-net-1226`):

| label | typical error against 1M-node searches | effect in games, 1/10-scale nets, one seed each |
|---|---|---|
| Lc0 stored score (strong net plus search) | 0.038 to 0.042 | control |
| BT4, one evaluation, no search | 0.049 to 0.051 | +0.3 [−5.5, +6.2] as full replacement on the Lc0 share |
| our stored labels, own positions | 0.064 (oldest pool 0.071, newer runs 0.057) | control |
| our net alone | 0.074 | +7.0 [+1.1, +13.0] blended in (planned weights 0.4 own, 0.15 Lc0) |

**Was the BT4 test fair?** For "replace the Lc0 scores by a strong net's", yes: scale fitted beforehand, everything else equal. For the wider idea, only partly:

- It replaced the *better* labels. Our own positions (42.8% of the pool), whose labels are worse, were never scored by BT4: the two label sets were matched only for Lc0 positions.
- It replaced instead of blending (offline, half and half was also worse than the stored score, by about 20%).
- It carried one number, not win/draw/loss or policy; and tactical positions are missing from the pool in either case.

So one cell is open: **a strong net scoring our own positions**. Three results speak against it:

1. The Lc0 labels got 53 to 64% worse in squared error on 57% of the pool, and the game result did not move visibly. Label accuracy in this range seems to matter little.
2. Swapping our oldest positions (label error 0.071) for newer ones (0.057) gave −3.5 [−9.4, +2.5]. That is about the improvement a good teacher would bring.
3. The one gain came from the *least* accurate teacher. A likely reading is that the student learns smooth labels it is able to represent; a transformer's labels are harder to represent.

Caution: +7.0 and +0.3 differ by about 7 ±8, so even that contrast is not established. The +7 may also be a head start that only helps short runs, as the rescoring study warned.

### (b) Richer targets

- **Win/draw/loss:** the raw Lc0 records already carry draw chances, so this needs a converter, not a teacher.
- **Policy:** the engine has no use for a policy in alpha-beta (closed), so it could only serve as an extra training signal.
- **Uncertainty:** three studies this week found that the net's errors cannot be foreseen well enough from the signals at hand.
- **Teaching the hidden layer:** the student has one wide sparse layer and a few narrow ones; there is no matching layer to copy. Our earlier distillation into a 512-wide net brought no gain in games.

### (c) Player

The data suit this best: we hold Lc0 records with visit counts, and published transformers clearly beat convolutions as search nets (+105 to +112 Elo at equal nodes, [Chessformer](https://arxiv.org/abs/2605.19091)). Speed decides against it:

- Today's Monte Carlo engine runs about 318,000 positions/s on one CPU thread and 233,000 on the 1080 Ti.
- A 5M-weight transformer would manage about 5,000/s on that card (section 3): six halvings. Our own notes price a halving at about 115 Elo near today's speed; less at high counts.
- The best case measured for a better value (Rustduck's 1,000-node score at each leaf) is +156 [+126, +187], at 800 simulations. A better policy adds something unknown, but hardly several hundred Elo.
- On a rented 5090, about 57,000/s, the gap is 2.5 halvings and the outcome is open. Collecting 128 leaves at once also cost 61 Elo at 16,000 simulations.

This becomes the best use if we own a modern card and the Monte Carlo engine is resumed for play on that card.

## 2. Best use: teacher for our own positions. Size

**What it must reach.** Error against judge B (release 1.0, 1M nodes; the 70,000 positions of the rescoring study) of **0.055 or less on own positions**, the gate set on 26 December.
Our stored labels are at 0.064. BT4 reaches 0.049 on Lc0 positions; its error on ours is unknown.

**Design.** 64 tokens, one a square. Input: piece, side to move, castling, en passant, fifty-move counter. Encoder only, no history (our positions have none).
Attention with a learned bias for each pair of squares, later one that depends on the position: this is where chess transformers gain most, +83 Elo over absolute encoding at 4M weights
([Chessformer](https://arxiv.org/abs/2605.19091)); Leela's [blog](https://lczero.org/blog/2024/02/transformer-progress/) values each of its two steps at about 50% more size.
Outputs: win/draw/loss, plus policy as a side task where visit counts exist. Built from the published ideas, our own way.

| | small | middle | large |
|---|---|---|---|
| layers x width, inner width, heads | 8 x 256, 768, 8 | 10 x 512, 1024, 16 | 13 x 768, 1536, 24 |
| weights without the attention bias | 5.2M | 21M | 61M |
| multiply-adds a position | 0.35G | 1.38G | 4.0G |
| error on own positions, alone (guess) | 0.063 to 0.070 | 0.056 to 0.064 | 0.052 to 0.059 |

The error row interpolates between our net (0.074) and BT4 (0.049, 7.6G). It is the weakest number here. Published support for the slope:

- [Chessformer](https://arxiv.org/abs/2605.19091), human move prediction: 55.4, 56.6, 57.1% at 5, 23 and 79M weights, so each step brings less.
- [Mastering Chess with a Transformer Model](https://arxiv.org/abs/2409.12272): doubling size near 6M weights brings about 1.5 points of policy accuracy.
- [Searchless chess](https://arxiv.org/abs/2402.04494): 2025, 2259 and 2299 Elo at 9, 136 and 270M weights.

**Smallest that could serve: the middle one**, and only if the guess is on the kind side. The small one would hardly beat labels we already have.

## 3. Data

| need | have | gap |
|---|---|---|
| training: 1 to 4 billion positions with good scores | about 12.1B Lc0 2024 positions (ODbL, accepted), stored score error 0.04 | none for a value net. Castling, en passant and counters are not in our packed format, so the teacher would not see them |
| policy targets | not in our packed files (the move played is not stored). Lc0 records with visit counts in engine-learning: 210M unfiltered positions, about twice that with the second batch | enough for the small net's side task only; at 320 bytes a position 1B is 320 GB, which we cannot store. No downloads from Leela's servers |
| positions to score | own share 9.1B; oldest pool (`pool8`) 3.2B has the worst labels | scores are 2 bytes each: 6 GB for `pool8`, 18 GB for all own |

- **Train on Lc0 positions only, score only our own.** Trained on our own labels it would learn their errors.
- **Validation:** val-g13 and val-g19 (own), Lc0 March 2024, and the study's 70,000 positions with 1M-node judges. None is ever trained on. The study positions from training months must be taken out of the teacher's training data too.
- No data of other engines (on hold).
- Disk today: 38 GB free on the desktop's main drive, 46 GB on E, which is 98% full. The middle plan fits; stage 1 needs care (section 5).

## 4. Cost

**How the speeds were calculated.** Training is three times the forward multiply-adds.

- *GTX 1080 Ti, scoring:* 1.8T multiply-adds/s, from our own measurement (net 16384/2048: 33.6M at 53,000 positions/s). Training: 1.2T, a guess, full precision only.
- *RTX 5090:* 12T training, 20T scoring, guesses. Check: Chessformer's 4M-weight runs did 1.4M steps of 2,048 in about four days on one A100, about 8,300 positions/s or 6.4T. If the 5090 only equals that, double the training cost.
- Price $0.42 an hour, the middle of $0.35 to $0.50.

| | small, 5M | middle, 21M | large, 61M |
|---|---|---|---|
| training, positions/s: 1080 Ti / 5090 | 1,100 / 11,000 | 290 / 2,900 | 100 / 1,000 |
| scoring, positions/s: 1080 Ti / 5090 | 5,100 / 57,000 | 1,300 / 14,500 | 450 / 5,000 |
| training positions (guess) | 1B | 2B | 4B |
| training on a 5090 | 25 h, $10 | 190 h, $80 | 1,100 h, $470 |
| training on the 1080 Ti | 10 days | 80 days | over a year |
| scoring `pool8`, 3.2B, on a 5090 | 16 h, $7 | 61 h, $26 | 180 h, $75 |
| scoring all own, 9.1B, on a 5090 | 44 h, $19 | 175 h, $73 | 500 h, $210 |

The $2.89 of credit buys about 6.9 hours: 270 million positions of the small net.

**Writing the trainer.** In Rust and CUDA as we have it: attention, normalisation, softmax, optimiser, mixed precision and gradient checks by hand, and it would still be slower than tuned libraries. In PyTorch: a short program plus a reader for our packed files.
**I recommend PyTorch for this experiment only.** engine-learning already trains its policy nets that way, the engine is untouched, and its output is a file of scores. The desktop has no PyTorch in the places I looked;
whichever version is chosen must still support Pascal cards. This is the owner's decision.

## 5. Stages and bars, fixed now

**Stage 1, no transformer, can end the project.** About 7 h of the 1080 Ti (three 1/10-scale nets at 2.3 h), some hours of CPU scoring, 8,000 games on OpenBench.

- *Question:* does the student improve when the teacher does? The new threat net is the better teacher: static error 15% lower than the last design's.
- *Arms:* same student as before (`a-s1` shape and data), same blend weights (own 0.4, Lc0 0.15), scale refitted for each teacher. T0: teacher as in the +7.0 test, seed 1 exists, seed 2 is new and already wanted. T1: the threat net as teacher, seeds 1 and 2.
- *First, on the CPU:* the threat net's error on the study's positions. If it is not at least 8% below the old teacher's there, the test has no lever: stop and think again.
- *Match:* T1 against T0, 4,000 games for each seed at 100k nodes; together about ±4.2.
- *Bars:* **+5 or more with the lower end above 0: go on. Below +3: closed, no transformer teacher.** Between: 4,000 more games once, then below +5 is closed.
  With no true effect this stops at once about nine times in ten; a true +5 is wrongly stopped at once about one time in six.
- *What it cannot show:* whether a far better teacher helps when a slightly better one does not. I would accept that risk.
- *Disk:* a second full set of scores is about 42 GB and does not fit safely beside what is there. Score only the positions a run reads (about 37%), or the owner frees space.

**Stage 2, small transformer, about $2.60** (needs PyTorch or a trainer, and the owner's word on the card). 250M Lc0 positions, 6.1 h on a 5090; nets saved at 60, 125 and 250M.

- *Bar:* error on own study positions at least 8% below the threat net's, and still falling by at least 3% over the last doubling. Otherwise closed.

**Stage 3, middle transformer, about $106** ($80 training, $26 scoring `pool8`). Only with the owner's money.

- *Bar at a quarter of the training ($20):* 0.060 or less on own positions. *At the end:* **0.055 or less**, else nothing is scored.
- *Then:* `pool8` blended, two 1/10 nets against the best cheap teacher's: +5 with the lower end above 0, or it stops. Only then the rest of our data (about $47 more).

**The large net:** not planned.

## 6. What would make it worth more than the alternatives

Stages 2 and 3 cost about as much as 24 ordinary nets. For that to be right, all of these must hold:

1. better teachers make better students (stage 1), and the gain survives at full training length;
2. 21M weights reach 0.055 on our positions with 2B positions of training;
3. the gain carries over to a student that already has attack inputs;
4. the next ordinary nets and the tactical positions bring clearly less per dollar than now. Both are untouched and cheaper: tactical positions need a rule, a search for labels and one 1/10-scale net.

**What would change the answer:** stage 1 passing; the owner buying a modern card, which removes most of the dollar cost and opens the player's role; or our own positions becoming the main source of data again, with Lc0's no longer usable.

## 7. The strongest argument against this recommendation

The case that label accuracy hardly matters rests on single-seed 1/10-scale nets with ranges of about ±6 Elo, and the one cell where a strong teacher should help most, our own badly labelled positions, was never tested.
About 30% of our net's static error stays unexplained by every cheap signal we tried, which points to stronger nets as the only source of that knowledge. A teacher's labels, once made, would also serve every later net,
so its cost is spread. Stage 1 may stop the project because its teacher is only 15% better, while a transformer might be 25 to 30% better.
