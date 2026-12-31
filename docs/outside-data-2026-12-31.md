# Data and evaluation: what research outside chess offers us (31 December 2026)

Reading, plus small sums on files we already have. No games, training, builds or servers. **E** = measured (here or in the source), **G** = my guess. Intervals are 95%.
Rules for my own sums were written down before the results (`research/outside-data-1231/registered.txt`); where I looked first, it says so.

## 1. The answer

1. **Most data ideas from language models do not carry over.** Selection, pruning, curricula and attribution pay where the pool is dirty and the target is a chosen subject. Ours is filtered chess, and every matched mix came out level.
2. **The reading was worth it for its questions, not its recipes.** Three of them, put to our own files, found something:
   - *Does the test population match the target population?* **It does not.** Against the weaker half of our ladder opponents, one more man on the board at move 20, **at the same score, from the same opening, against the same opponent**, is worth **+0.019 ±0.005 points a game** (about 14 Elo).
     Against the stronger half: 0.001 ±0.002. Self-play cannot see this: what one side gains there the other loses. (section 3.1)
   - *How much of a poor proxy's scatter is only its own noise?* **Much of it.** The mean of two forecasts we already make, validation loss and error against deep outside values, scatters **5.8 Elo** on pairs without attack inputs, against 7.3 and 6.9 alone, and both parts are still noisy. (3.2)
   - *Does training on one's own output drift?* **In one corner, yes.** In the self-play of the 16 December engine **116 of 354 games that reached rook and king against bare king were drawn**. In the November set: 0 of 297. (3.3)
3. **No offline test will replace games.** The best I can promise is a forecast worth 900 to 1,900 games of the 4,000 we play for an arm (section 4).
4. Expected list points of everything here together: about +3 (G). One of the ideas has a tail.

## 2. Ranked

| # | Idea | Engine | Expected Elo (G) | Odds | Cost | Killed by |
|---|---|---|---|---|---|---|
| 1 | Keep men on against weaker opponents | both | **+2 on the list** (-2 to +6), 0 in self-play | 30% for +3 or more | one day of work, 8 server-hours | under +8 against the weaker half in 16,000 games |
| 2 | A large set of deep outside values, joined with the loss | Rustduck; the same set serves the Monte Carlo value net | none itself; saves 1,000 to 1,500 games an arm | 45% | half a day, 1 server-hour, no card | scatter above 4.5 on known pairs |
| 3 | Decided endings in self-play settled by our tablebase code | Rustduck | +0.5 (0 to +2) | 80% that it is right, 20% that it can be seen | half a day, no card | fewer than 5% of rook endings against a bare king drawn by today's engine |
| 4 | Games at 25,000 nodes in place of 100,000 | Rustduck | none itself; up to four times the games | 25% | 2 server-hours | a known data arm misjudged by over 10 Elo |
| 5 | Bet: a value for a fallible opponent (section 5) | both | +3 (0 to +25) | 5% for a leap | after 1 only | 1 fails |

`tried.py` finds nothing for "contempt", "weaker opponents", "tablebase" in data generation, "clean test". Overlaps are named below.

## 3. The candidates

### 3.1 Keep men on against weaker opponents
- **Where from.** Off-policy evaluation and proxy metrics share one warning: a measure taken on another population than the target can be precise and wrong. Our gate is self-play, our target a list of other engines. We credit self-play gains at 0.3 to 0.55 on the list, and draws do not explain all of the gap (`literature-process-2026-12-30`).
- **Evidence (E, 16,200 stored ladder games, 15 opponents).** Our score after move 20, and men then on the board:

| our score within 0.25 | men 18-21 | 22-25 | 26-32 |
|---|---|---|---|
| against the 7 opponents we beat most (61 to 81%) | 0.530 ±0.012 | 0.593 ±0.011 | **0.659 ±0.014** |
| against the other 8 | 0.503 ±0.005 | 0.505 ±0.004 | 0.507 ±0.007 |

  With opening and opponent held fixed (only repeats of the same opening against the same engine are compared), points a man: weaker half **+0.019 ±0.005** (score within 0.5; 2,785 games), +0.018 ±0.003 (all scores; 7,466 games); stronger half +0.001 ±0.002.
  Men on the board still vary by 1.6 (sd) in that comparison, so play decides them, not only the opening.
- **What I registered and how it went.** "Board features explain at least 0.03 points beyond score and opponent": all 15 opponents together **0.021 [0.018, 0.024], a miss**; the weaker half 0.042 [0.036, 0.047], the stronger 0.009; shuffled features nothing. The halves were not in the registered text, so the split is a finding to be confirmed, not a pass.
- **Mechanism.** With many men on, a weaker engine has more occasions to err. The engine cannot know it: its value is the result against itself.
- **Strongest reasons against.** (a) It is a correlation: weaker play may itself keep men on. (b) Steering costs quality. (c) Stockfish's developers removed contempt in June 2021 and [wrote](https://nextchessmove.com/dev-builds/sf14/ed436a36bade82422753f8be9c16d790232e9c91) that they had tried hard to make it work with NNUE and nothing did.
  (d) In real lists the opponent is unknown, so it must cost nothing against equals; the 0.001 above says there is room.
- **What we have that is close.** "Hard-to-answer moves" (28 Dec, closed: +0.012 [-0.013, +0.040] against ourselves; its note says "hard answers only for a known, much weaker opponent"). There the difficulty of a *move* had to be forecast; here one plain property of the position carries the effect. No contempt of any kind has been tested here.
- **Kill test.** One term for the side to move at the root: a few centipawns for every man still on, fading as the score leaves zero, sign from the root side, off by default. Two sizes looked at in 1,000 self-play games only to see that men do stay on (at least 0.5 more at move 20) at a cost under 5 Elo.
  Then the chosen size and main each play 8,000 games against four engines of the weaker half and 4,000 against three of the stronger, 20+0.2. Error of the difference: about 3.6 and 3.9 Elo (one sd).
  **Bar: at least +8 against the weaker half with the lower end above 0, and no worse than -5 against the stronger.** A true +12 passes 87%, a true 0 1%. The opponents' programs must first be put on the servers.
- **Size.** One man is about +14 there, about +6 over the whole list. I expect to win half a man net of costs.
- **Monte Carlo engine:** easier still, since the bonus enters the value of a leaf from the root's side. Leela has an opponent-strength option (["contempt"](https://lczero.org/blog/2023/07/the-lc0-v0.30.0-wdl-rescale/contempt-implementation/)); its page gives no measured Elo.

### 3.2 A large set of deep outside values, joined with the loss
- **Where from.** [Tripuraneni and others](https://arxiv.org/abs/2309.07893): the best proxy is a weighted mean of several, with weights that depend on their noise. [Tiny benchmarks](https://arxiv.org/abs/2402.14992) and [prediction-powered inference](https://arxiv.org/abs/2311.01453) do the same sum in other words.
- **Evidence (E).** Pairs of our nets with known results at 100,000 nodes (`net-gain-1229`), scatter in Elo with game noise removed. "Mean" is the mean of the two Elo forecasts, equal weights, fixed before computing.

| | all 34 pairs | without attack inputs | whole families left out | the same, without attack inputs |
|---|---|---|---|---|
| validation loss | 9.6 | 7.3 | 16.5 | 10.6 |
| M0, 10,000 quiet positions, outside judges | 9.2 | 6.9 | **9.3** | 7.0 |
| **mean of the two** | **6.7** | **5.8** | 10.4 | **5.9** |
| with the captures net, 35 pairs: loss / M0 / **mean** | 11.3 / 12.2 / **9.7** | 11.2 / 11.2 / **9.9** | 14.8 / 13.1 / **10.2** | 12.7 / 11.3 / **9.8** |

  Better in seven of eight columns; resampled by baseline the gain is not certain (mean less loss -2.7 [-6.2, +0.8]).
- **The noise in the rulers themselves (E):**
  - The loss on the 200,000 positions of that study carries 3.5 Elo of sampling error a pair, out of 5.2 of scatter (without attack inputs). On the full 1.05M it would be 1.5.
  - M0 on 10,000 positions: ±2.1 to 3.5% a pair in the six pairs published, at 4.4 Elo a percent 5 to 8 Elo (one sd; less between near twins). So "M0 is no better than the loss" was said with a blunt instrument, not refuted.
- **Test.** 300,000 quiet positions, at most 5 a game, half own and half Lc0 March 2024, games never trained on, over 5 men; two outside engines at 50,000 nodes: 30 billion nodes, under an hour for the servers if they run at our speed. M0's noise falls to 1 to 1.5 Elo.
  Score every pair whose nets we still have, plus the nets with large known data effects (list in `literature-nets-2026-12-30`, idea 5). Formula frozen now: mean of the two lines.
  **Bar: scatter without attack inputs at most 4.5, families left out at most 7, every pair beyond 12 Elo with the right sign.** Then its forecasts for the next eight nets are written down before games; drop it if two miss their 95% range.
- **Overlap.** Idea 5 of the nets review proposes 100,000 such positions as a filter for data arms. New here: the noise sum that says why the old M0 looked weak, the joint forecast, and its use beside games instead of as a filter.
- **Against it.** The captures net (-64) was forecast at -15 and -26. A net that *learns something else* breaks any fixed ruler (section 4).

### 3.3 Decided endings settled by our tablebase code
- **Where from.** Work on training from one's own output: replacing data tends to collapse, and [a correct outside checker](https://arxiv.org/abs/2406.07515) prevents it; [a later paper](https://arxiv.org/abs/2510.16657) adds that the gain ends where the checker's knowledge ends. A tablebase is a checker without error.
- **Evidence (E).** Rook and king against bare king, own sets:

| set | share of positions | games drawn | |
|---|---|---|---|
| `valL1008`, November | 0.37% | 0 of 297 | |
| `pool7`, 1M positions | 0.65% | 16% of positions | shuffled, games not countable |
| **`val-g19`, engine of 16 Dec** | **1.70%** | **116 of 354** | a drawn one fills 96 positions, a won one 28 |
| Lc0, January 2024 | 0.04% | 3% of positions | |

  Queen against bare king in `val-g19`: 19 of 242 drawn. The mean label says 0.97, the mean result 0.69. In all, 3.7% of `val-g19` is drawn with a score above 600, and 10% of its positions have five men or fewer.
- **Mechanism, a loop (G).** The generator ends a game as won at a score of 1,000. This net gives the ending about 780 in the engine's units, so the game goes on; at 5,000 nodes the engine does not find the mate and the 50-move rule draws it; the next net learns a still lower value. Our result-skip drops only about 44% of such records.
- **Test.** An hour on the desktop: count drawn rook endings against a bare king by source over the whole own pool. And 2,000 games of today's engine with the generator: **if under 5% of them are drawn, close it.** Otherwise settle games at five men with our own `syzygy.rs`, before the next batch. No arm: +0.5 cannot be seen. It also saves a tenth of the positions we pay for.
- **Overlap.** A note of 8 November describes another engine doing this and calls it high effort, because we had no tablebase code then. Leela rescores all its data so, by its own notes. I have seen no Elo figure.
- **By the way:** an engine that draws rook against bare king at 5,000 nodes a move may do so in a bullet game without tablebases. Worth one look.

### 3.4 Games at 25,000 nodes
- **Why.** The only cheap measure in which net, search and reached positions all take part is a shorter game. 16,000 games at 25,000 nodes cost what 4,000 at 100,000 do and have half the error (1.5 against 3.1 Elo), so they win if the change of conditions adds less than 2.7 Elo (one sd).
- **Known against it (E).** At 1,000 nodes layouts agreed in 7 of 8 pairs, data arms in 1 of 8: own data only +46 there and -15 at 200,000; Lc0 only -178 and -28. Whether 25,000 is far enough was never measured.
- **Test.** The two arms above, `mixg15` (-6) and one layout, 4,000 games each at 25,000 nodes. **Bar: every one within 10 Elo of its result at 200,000.** I expect it to fail for data and hold for shapes; then shapes alone move to 25,000 nodes.

## 4. What would a test with a real chance look like?

A stand-in works if the whole effect runs through it (Prentice's condition), in the population that matters, with less noise than the thing itself. For a net:

1. **The effect must run through it.** `captures-s1` got 21% better at the tree's nodes and lost 64 Elo, because quiescence already supplied what it had learnt. That is the *surrogate paradox* of medicine: a better marker, a worse patient. A static measure cannot know what the search supplies already.
2. **The population changes with the net.** A frozen sample is off-policy for the new net. The two cures are to weight by how likely the new net reaches a position, which nobody can compute for a tree, or to let it play.
3. **Every known result of ours is one noisy point.** The pairs are few and share baselines. An archive of 262 experiments with a noisy target [behaves like about ten](https://arxiv.org/abs/2610.08194) for judging proxies; ours has 35. **So the archive can throw out bad rulers but cannot pick the best of many.** Each further clever measure on the same 35 pairs mostly tests luck.

Therefore: few rulers, frozen, large samples, joined with games instead of replacing them. Worth in games `(174 / scatter)²`: 5.8 gives 900, 5 gives 1,200, 4 gives 1,900. Added to 4,000 games that is 5,000 to 6,000 games' precision.

**Tried here (E), one more candidate and it failed.** In a tree the bound comes from the same net, so an error shared by all positions of a game should cancel. Candidate fixed first: error of the score half with the mean of each game taken out. 30 pairs: scatter 8.6 against 8.1 for the loss, needed 3 better. **Closed.**
Seen beside it, not registered: the shared part of the error does predict badly (16.5), so the idea points the right way; and the loss on positions with over 10 men scatters 6.8, families left out 11.1 against 14.6. One of nine columns, so probably luck; print it, do not use it.

**Why games are already cheap per node.** The move test of 29 December: 3,000 positions, outside judges, the +56 net seen at -0.130 ±0.131, that is ±56 Elo for about 6 billion nodes, judges included. The same nodes play about 500 games: ±17 Elo.
And the variance-reduction tools of poker do not apply: [AIVAT](https://arxiv.org/abs/1612.06915) saves a factor of 10 by removing luck of known probability (cards, mixed strategies). Our games have none after the opening, and colours already pair that.
Likewise a game cut short and judged by a strong engine saves time and loses information in the same proportion.

## 5. One big bet: a value for a fallible opponent

- **New information.** All our labels say what happens when an equal plays on. None says **who goes wrong where**. The table in 3.1 shows this is not in our data and is large: 0.53 against 0.66 at one and the same score. The bet is a second output of the same net: the result to expect when the other side is weaker by a stated amount, read from the side to move at the root.
  Not only men on the board, but closed centres, kings, long plans: whatever makes weaker engines fail.
- **Data.** Self-play between ourselves at 5,000 and at 1,500 nodes, the weaker side marked. About 100M positions; at these budgets a day or two of the servers. The generator needs one option. A free extra: the difference of the two outputs is a map of what our own weaker self misjudges.
- **Why it may not have been done.** Testing is self-play almost everywhere, and self-play is blind to it by construction. I have not found an alpha-beta net trained this way. Near: Leela's option rescales one output by a formula; [Search-contempt](https://arxiv.org/abs/2504.07757) freezes the opponent's visits in a Monte Carlo search and reports +150 in odds chess (one author, Leela's odds bots);
  [AZdb](https://arxiv.org/abs/2308.09175) gained 50 Elo from a team of styles by choosing a player for each opening.
- **What it is not.** It does not foresee the net's errors against the truth, which some twenty closed ideas needed. It learns a different quantity.
- **Ceiling test, a day.** Test 3.1 is its crudest form. Two more hours: replay stored positions of the ladder games within 0.5 of level, 200 of them where many-men and few-men moves score within 5 centipawns; play each choice out 20 times, we at full strength, the opponent at a third of the nodes.
  **Bar: the better choice for the weaker opponent wins at least 0.02 points more a game (lower end above 0) and costs under 0.005 against an equal.** If near-equal moves do not differ by that much, nothing can be steered, and the bet is dead.
- **Odds.** 5% for +25 list points, 20% for +5. It does nothing against Stockfish itself; that has to be said to anyone who wants the leap to mean first place.

## 6. Looked good, is not

- **Correcting the score label by kind of position** (calibration by groups, [Hébert-Johnson and others](https://arxiv.org/abs/1711.08513)). If scores were wrong by kind, correcting them would remove noise for free. Registered bar 0.5%. Own data 2.4% [1.9, 2.9]: a pass on paper, **but 90% of it is endings with ten men or fewer, and 68% rook against bare king alone**: section 3.3, not a label scheme. Lc0 data 0.13%.
  With over 24 men 0.04 and 0.07%. No arm.
- **Active testing** ([Kossen and others](https://arxiv.org/abs/2103.05331)): label only where models disagree. Sound, and useless here: our deep labels serve every later net, and 300,000 cost under an hour.
- **Item response theory, tiny subsets.** They save questions when asking is dear. A net answers a million positions in seconds.
- **Data chosen by which texts' loss tracks the benchmark** ([Thrush and others](https://arxiv.org/abs/2409.05816), 90 models). The best idea of the group for us in principle: find the kinds of position whose loss follows Elo and train on those. With 35 pairs, 14 of them level, it would fit noise; phase weights from 72 nets already failed to carry over.
- **Attribution (datamodels), influence.** [DsDm](https://arxiv.org/abs/2401.12926) needs a target and thousands of small trainings; its own finding is that "clean-looking" data did not beat random choice. [BETR](https://arxiv.org/abs/2507.12466) reports 2.1 times the compute from matching data to the tests, and needs *less* filtering as models grow. We match already: self-play is the target.
- **Weak-to-strong** ([Burns and others](https://arxiv.org/abs/2312.09390)): a strong pretrained model finetuned by a weak one. We have no pretrained strong net; relabelling is tried (+3.8 [-0.4, +8.0]; Leela labels +0.3).
- **"Even 1% of synthetic data collapses a model"** ([Dohmatob and others](https://arxiv.org/abs/2410.04840)): a statement about regression on labels drifting from the truth. Our results come from the rules of chess, and own plus Lc0 beats Lc0 alone by 28. Only corners like 3.3 fit.
- **Symmetry.** [Brehmer and others](https://arxiv.org/abs/2410.23179): built-in symmetry beats augmentation at every budget. We have both that chess offers: side to move, and left to right by the king's half.
- **Bellman error as a test without labels.** [Fujimoto and others](https://arxiv.org/abs/2201.12417): poor even on the net's own positions; errors on the two sides cancel. Our "jumps two plies apart" failed the same way on 22 December.
- **Ranking pairs of moves, look-ahead labels, hard examples, curricula, coresets, weighting by loss, repeats:** closed here or covered on 30 December. I found nothing that reopens them.

## 7. What was read

**M** = main text or most of it, **P** = the parts that matter to us, **A** = abstract and introduction, **S** = a page summary by a small model or a search extract only.

| Source | Read | Verdict for us |
|---|---|---|
| [Choosing a proxy metric](https://arxiv.org/abs/2309.07893) | A (introduction; whole method read on 30 Dec) | basis of 3.2 |
| [The noise is the signal](https://arxiv.org/abs/2610.08194), Oct 2026 | P | small archives cannot rank many proxies. One firm, one author, one archive |
| [Decision rules across weak experiments](https://arxiv.org/abs/2502.08763), Netflix | P | judge a rule by what it would have earned, on split data; +33% there. A way to choose our gates later |
| [Imperfect surrogates](https://arxiv.org/abs/2311.04657) | A | same group; theory |
| [PROXIMA](https://arxiv.org/abs/2604.14352) | S | nothing beyond the above |
| [Prediction-powered inference](https://arxiv.org/abs/2301.09633), [PPI++](https://arxiv.org/abs/2311.01453) | P / A | cheap predictions beside few true labels. Needs both on the *same units*; a net is one unit |
| [Active testing](https://arxiv.org/abs/2103.05331), [surrogate estimators](https://arxiv.org/abs/2202.06881) | P / S | section 6 |
| [tinyBenchmarks](https://arxiv.org/abs/2402.14992) | P | 100 items for 14,000 within about 2%: far too coarse for us |
| [Error bars for evaluations](https://arxiv.org/abs/2411.00640) | S | cluster and pair the errors; we do |
| [AIVAT](https://arxiv.org/abs/1612.06915) | P, results | section 4 |
| [Bellman error](https://arxiv.org/abs/2201.12417), [revisited](https://arxiv.org/abs/2302.00141) | A | section 6; the second makes it work with an extra fitted target, which is our deep search |
| [Scaling laws unreliable downstream](https://arxiv.org/abs/2507.00885) | A | only 39% of 46 tasks follow the loss smoothly: a poor loss-to-Elo line is normal |
| [SuperValid](https://arxiv.org/abs/2605.28179) | A | validation texts made for the target predict better when the *data* change: supports outside labels over our own |
| [Observational scaling laws](https://arxiv.org/abs/2405.10938) | A | needs about 100 unlike models |
| [Perplexity correlations](https://arxiv.org/abs/2409.05816), [DsDm](https://arxiv.org/abs/2401.12926), [BETR](https://arxiv.org/abs/2507.12466) | A | section 6 |
| [Strong model collapse](https://arxiv.org/abs/2410.04840), [verification](https://arxiv.org/abs/2406.07515), [the later paper](https://arxiv.org/abs/2510.16657), [curse of recursion](https://arxiv.org/abs/2305.17493) | A (last one title only) | 3.3 |
| [Multicalibration](https://arxiv.org/abs/1711.08513) | A | section 6 |
| [Weak-to-strong](https://arxiv.org/abs/2312.09390), [equivariance at scale](https://arxiv.org/abs/2410.23179) | A | section 6 |
| [AZdb](https://arxiv.org/abs/2308.09175) | A | 50 Elo from a team; a choice per opening does not fit one small net |
| [Adversarial policies in Go](https://arxiv.org/abs/2211.00241) | A | over 97% wins against KataGo with search: average strength hides holes that self-play never visits. Supports section 5 |
| [Search-contempt](https://arxiv.org/abs/2504.07757) | P, results | section 5; 100-game samples |
| [Leela contempt page](https://lczero.org/blog/2023/07/the-lc0-v0.30.0-wdl-rescale/contempt-implementation/), [Stockfish on removing contempt](https://nextchessmove.com/dev-builds/sf14/ed436a36bade82422753f8be9c16d790232e9c91) | S | 3.1 |

Eight sources in good part, about twenty as abstract and introduction. **Nothing was read cover to cover.** Not reached: the TalkChess thread on contempt with NNUE. The medical literature on surrogates is used from general knowledge, not reread.

## 8. Where I am unsure

- 3.1 is observation. That men are kept on *because* the weaker engine misplays, at equal score, is possible; only the match tells.
- "Weaker half" means engines we score 61 to 81% against at 120+1, mostly by build and age. The list's top opponents are not among them.
- In 3.3 the loop is inferred; how much of the training pool is affected is not known. `val-g19` itself is never trained on.
- The mean of two forecasts was compared on pairs that others had already studied for a week. The new set, and nets to come, are the test.
- All sums that use `val-g19` take it as cut on 29 December: 200,000 positions in 1,000 blocks.
