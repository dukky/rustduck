# Decisions, search and learning from search: reading outside chess, 31 December 2026

Bandits, stopping, noisy maxima, calibrated uncertainty, search with language models, reinforcement learning, tuning. Reading and small sums on stored data only: no games,
builds or training. **Measured** = our own data, **shown** = in a paper, **guess** = mine. Elo is self-play unless said otherwise.

## The answer

1. **That more nodes stop helping the Monte Carlo engine is not shown.** The -54 and -56 differ by -2 with an interval of ±45; the +25 to +30 one would expect lies well inside.
   One straight line through all four four-thread points (128 to 959 thousand nodes) fits well: +25 ±14 Elo a doubling against Monty. **Measure it before curing it** (test 0, about 55 core-hours).
2. **There are two sound reasons why it could happen, and they need different cures.** (a) A move with a small prior gets visits only in proportion to prior x √nodes, so blind spots stay blind; the joint tune has just raised this about five times at 100,000 nodes, by my sum.
   (b) Errors shared by a whole branch do not average out; no exploration formula cures that.
3. **For Rustduck the answer to "how to act well when errors cannot be foretold" is: a fixed margin, chosen by games, which we have.** Theory offers only one more lever, an *independent* second opinion.
   **Measured here: a second net is not one.** The errors of two of our nets correlate 0.92 on quiet tree nodes; averaging both takes 0.8% [0.1, 1.4] off the squared error (our bar for building was 2%). Only search brings independent information.
4. **Three ideas deserve a cheap test, all for the Monte Carlo engine.** Nothing here is worth a test in Rustduck.
5. **One big bet:** a learned rule that reads a node's own search record and says what the node is worth, in place of the plain mean. Leap 4%, useful gain 15% (guess).

| # | Idea | Engine | Expected Elo (guess) | Odds of an adopted gain | First cost |
|---|---|---|---|---|---|
| 0 | Does a doubling still pay at 500,000 nodes? | Monte Carlo | none, decides whether 1 matters | - | 300 long games, about 55 core-hours |
| 1 | The prior fades as a node's visits grow | Monte Carlo | +3 (0 to +12) | 20% | one constant, 2,000 games at 64,000 simulations, about 16 core-hours |
| 2 | Correct a node's mean for its lag (later visits know more) | Monte Carlo | +4 (0 to +20) | 17% | a log and a regression, 2 to 4 core-hours, no games |
| 3 | Error correction while searching (already ordered, 30 Dec): a kill test first | Monte Carlo | +5 (0 to +25) | 25% | the same log as 2 |
| B | Big bet: a learned value for a node from its search record | Monte Carlo | +2 (0 to +60) | 15%; leap 4% | the same log, then 400 games with a partial oracle |

One log serves 2, 3 and B. If it finds nothing, all three close in one evening.

## Question (a): what makes PUCT with fixed nets saturate?

**The evidence first (computed from questions 62 and 69, four threads, the same 100 openings).**

| our nodes a move | 128k | 224k | 494k | 959k |
|---|---|---|---|---|
| Elo against Monty (±33, ±33, ±35, ±29) | -133 | -87 | -54 | -56 |

- A straight line in log2(nodes): slope 25 ±14 a doubling, chi-square 2.4 on 2 degrees of freedom. A flat end is allowed, not shown: with a true +25 a doubling, a last step of -2 or worse comes up about one time in eight.
- One thread against Monty gave +32 ±17 a doubling (question 62), against Jackal +39 (61). Outside our engine, a 2025 chess net with PUCT-style search still gained about 50 Elo a doubling from 100 to 2,000 simulations
  ([Schultz and others](https://arxiv.org/abs/2412.12119), table 1). I found no published chess curve at 100,000 to 1,000,000 visits.
- Against ourselves a doubling was worth 138, 119, 97 (16,000 to 128,000 simulations, older nets; about half as many *evaluated* nodes, which is what the table counts), and still about 100 from 119k to 190k evaluated (question 67).
  Continued, that leaves at least +35 near 500k: smaller, not nothing.

**Mechanism 1: the prior never washes out.** PUCT gives a move that stays Δ behind about c·P·√N/Δ visits. Four times the nodes give a neglected move only twice the visits.
Grill and others show that the visits solve a regularised problem whose pull towards the prior fades only like 1/√N. The sum for our settings (Δ = 0.2, my rough renormalisation, value spread left out):

| visits at the node | exploration constant, old → tuned | visits to a move of prior 1%, old → tuned | prior 0.1%, old → tuned |
|---|---|---|---|
| 10,000 | 1.8 → 2.7 | 9 → 35 | 1 → 7 |
| 100,000 | 1.8 → 4.1 | 28 → 160 | 3 → 34 |
| 500,000 | 1.8 → 5.1 | 64 → 460 | 6 → 95 |

So the tune of question 63 attacks exactly this, with growth 0.67 **and** a flatter policy (1.2 → 1.75). Its visits to neglected moves grow like N^0.65 in place of N^0.5. If question 64 passes, most of what this cure can give is already taken.
Our own look at losing moves agrees that it is a part, not the whole: 31 of 136 had a reply with too small a prior, but handing over the right policy repaired only 13%.

**Mechanism 2: errors that a branch shares.** The mean of many leaves loses only the part of the error that differs from leaf to leaf. **Measured here** on Rustduck's quiet tree nodes (12,606, 3,330 searches): 16% [13, 19] of the squared error of the static value is common to one search.
That leaves about 6 hundredths of a point however many leaves are averaged. What is common to the *whole* search does not change the choice of move; what is common to *one root move* does, and our samples are too thin to measure that. It is what test 3 must find out.
The clearest outside case is Go: an adversary with 600 visits a move still won 72% against KataGo searching **10 million** visits a move ([Wang and others](https://arxiv.org/abs/2211.00241)). More search did not remove a blind spot that the net carries into every leaf.

**Mechanism 3: the mean lags.** Early visits, spent on moves since given up, stay in the mean. The bias dies out only like the share of wasted visits. In chess, averaging was blamed for UCT's weakness long ago ([Ramanujan and others](https://arxiv.org/abs/1203.4011)), though without a policy net.
More exploration, as just tuned, makes this lag *larger*.

**Mechanism 4: choosing the best of many noisy scores overrates it,** and more candidates make it worse. Language-model research has rediscovered this as "over-optimisation": with best-of-n against an imperfect judge, true quality rises, peaks and falls
([Gao and others](https://arxiv.org/abs/2210.10760)). For PUCT the visit count, not the highest value, makes the choice, so it is largely protected.

**Remedies with theory or replication**

| Remedy | Standing |
|---|---|
| Exploration that grows with visits | Theory asks for it: a logarithmic bonus is not enough in a tree, a polynomial one (N^¼/√n) is ([Shah and others](https://arxiv.org/abs/1902.05213)); they call AlphaZero's √N/n form qualitatively similar. Tuned here, awaiting question 64 |
| Prior mixed out as visits grow | Used by [Painter and others](https://arxiv.org/abs/2404.07732), weight falling like 1/log N; not tested alone. Idea 1 |
| Sequential halving at the root | Repairs a decline with budget in [language-model search](https://arxiv.org/abs/2603.21162), at budgets of tens of simulations. **Measured worse here** at our counts |
| Weigh or correct leaves by known error | KataGo only, by its author. Idea 3 |
| Recent visits count more | Two Go papers, one with nets (idea 2). Not tried here |
| Max-like or power-mean backups | Closed here (`MCTS_BEST` -15 and -8). In Go, Painter and others also found plain averages better, because the maximum passes on the net's noise |
| Better nets | The only cure for mechanism 2 that works everywhere |

## Question (b): acting well when the errors cannot be foretold

- **The textbook answer is a constant.** If nothing at the node tells where the error is larger, every node has the same error distribution given its score. The best rule is then a threshold on the score, shifted by a constant that balances the two costs. That is stand pat and reverse futility with tuned margins.
  Conformal methods, distributionally robust and "optimiser's curse" corrections all collapse to this: they choose or justify the constant. Halving or scaling it lost Elo here, so it is about right.
- **Shrinkage** (James-Stein, Smith and Winkler) moves noisy scores towards their average. With equal noise it changes no order and only rescales the margin. The net already does it: trained on squared error, it reports the average outcome given what it sees.
- **Combining estimates from other depths (Kalman style)** needs errors that differ. This was tested directly in `value-ceiling-1230`: hash entry, ancestors, siblings and five correction tables together took 0.3% ±0.7 off.
- **An independent second opinion** was the one door left. **Measured here**, on the 31,446 tree nodes of `net-gain-1229` with outside judges as truth. The two nets differ in width and inputs. Best weights were fitted on one half of the openings and read on the other:

| nodes | squared error, x10⁴: old net, new net, best mix | correlation of errors | taken off by the mix | cost of the wrong side of beta |
|---|---|---|---|---|
| all | 707, 614, 614 | 0.94 | 0.0% | 0.0% |
| quiet for the mover | 244, 226, 224 | 0.92 | **0.8% [0.1, 1.4]** | 4.8% less [1.4, 8.5] |
| quiet, after correction history | 225, 211, 209 | 0.92 | 0.8% [0.1, 1.5] | 4.5% less [0.5, 8.2] |

  The new net alone took 13% off. Even two equally good nets with this correlation would gain only (1 - 0.92)/2 = 4%, for twice the evaluation time. So "ask a second net near the threshold", ensembles, and mirrored or null-move views of the same net (which must be *more* alike than two nets) are closed on paper.
  The gain on the wrong side of beta is real but small, and that measure has already misled us once (`captures-s1`). Limits: one pair of nets; both learned from much the same data and labels; the judges' own error is about 2% of the quiet figure.
- **What this says.** The nets miss the *same* things. A static look at the board, by any net we train this way, stops there; what remains is only seen by moving pieces. This supports the verdict of 31 December: a better net or cheaper nodes, nothing in between.

## The candidates

### 0. Is there a plateau at all?
- 2 million against 1 million simulations a move (about 1 million against 500,000 evaluated), one thread, today's nets with the settings that question 64 leaves in place, 300 games. Scaled from 7 s a game at 16,000: about 55 core-hours, a night and a half on eight cores; ±15 to ±20 Elo expected, as most games are drawn.
- **Reading, fixed now:** on the trend above it should give +35 or more. **Upper end under +30: the plateau is real**, ideas 1 and 3 move up. **Lower end above +15: closed**, the four-thread result was chance or belongs to Monty. Otherwise: open, and not worth more games.
- It says nothing about 10+0.1, where we search about 50,000 evaluated nodes and no plateau is suspected. If only that clock matters, skip it.
- Sharper than repeating the arms against Monty: there 800 games an arm still leave ±24 on the difference.

### 1. A prior that fades with visits
- **Mechanism.** Today one temperature serves nodes of 5 and of 500,000 visits. A net's opinion should rule while there is nothing else and count for less later. Temperature T(N) = T0 + g·ln(1 + N/4000), the exploration constant unchanged.
- **Evidence.** The tune moved growth and temperature the same way at once. Painter and others mix the prior out as 1/log N, but tested the whole method in Go (57-43 and 58-42 over 100 games, with four to five times the trials of their PUCT). Weak.
- **What is close.** `MCTS_PTEMP` constant (questions 26, 29, 33), `MCTS_RPTEMP` (tuned to the same value as the tree), `MCTS_CGROW`. A growing temperature I did not find in our notes. Why it may differ: growth lifts all moves in proportion to their prior; temperature lifts the *smallest* most, and those hold the missed replies.
- **Strongest reason against.** The root temperature did not want to differ from the tree's in the tune, and the root is the node with the most visits.
- **Kill test, after question 64.** 64,000 simulations, 2,000 games: g = 0.15 with T0 lowered so that the average over visits is today's, against the settings then in place. **On if at least +8 with the lower end above zero; dead if the upper end is under +8** (±8 expected). On means a timed match, not a merge.
- **Cost.** Priors are stored per node, so they must be recomputed when a node crosses a few visit marks (4,000, 16,000, 64,000): rare, cheap, about 40 lines in two trees.

### 2. Take the lag out of the mean
- **Mechanism.** If the bias of a node's mean falls like N^-½, then (mean now - mean at half the visits) shows its direction: the limit is the mean plus 2.4 times that difference. A small part of that shift, about 0.3, would be used.
- **Evidence, better than I expected.** [Li and Lim](https://arxiv.org/abs/2001.09325) let old visits fade slowly (weight of a new result at least 0.00001 to 0.001) in PUCT with policy and value nets: 53.9, 56.9 and 55.1% of 1,000 games each in 19x19 Go at 1,600 simulations (about +27 to +48 Elo, ±22), but only 50.3 to 52.9% in 9x9.
  Accelerated UCT (Hashimoto and others 2011) reports gains of the same kind in Othello, Havannah and Go. Against it: weak nets, an exploration constant of 0.5 that was not tuned for the baseline, and no chess result found.
- **What is close.** `MCTS_BEST` (towards the favourite move, lost) and `MCTS_PROVENMEAN` (-3). Both use *which* move is best now; this uses how the value has *moved*. The two failures are the reason for the low odds.
- **Kill test, no games.** In 2,000 game positions log every node when it reaches 64, 256 and 1,024 visits: mean, mean at half, own value, best child's mean, spread. Truth: a fresh search of that node with 64 times the visits by the same engine. Split by game. **Go on only if the trend term takes at least 5% off the squared error
  of the mean beyond the other columns, and with the same sign at all three sizes.** Control: trends shuffled between nodes. Then the simplest form is played, fading old visits: one constant, a few lines in the backup, 1,000 games at 64,000 simulations, on to a timed match at +10 with the lower end above zero.

### 3. Error correction while searching: look before building
- Already ordered by the owner to follow the tune (KataGo's subtree bias correction). What this review adds is a test before one to two days of building.
- **Same log.** For each node with 64 visits or more: error = net value minus the search's value. How much of a node's error is foretold by the mean error of *other* nodes in the same search with the same key (previous move and pawns)? **Bar: 5% of the squared error on held-out games, clear of what the search-wide mean explains.**
  The search-wide mean must be taken out first: it is 16% in Rustduck's trees and cannot change a move.
- **For it:** the same idea is worth 38 Elo in Rustduck at 100,000 nodes as correction history. **Against it:** the leaves already use Rustduck's net and our own correction net, and finer keys have added nothing in Rustduck.

## One big bet: let the engine learn what its own search record means

- **What is new for the engine.** Today a node is worth the plain mean of its visits, and nothing learns from *how* that mean came about. The record of a node with 64 visits or more holds what no static net can see: whether the value is sinking, whether a refutation came late, whether two moves or one hold it up,
  how far the policy was wrong, whether our two value nets disagree below it. A small net (perhaps 20 numbers in, 16 hidden units) reads this and gives the node's value, which is passed up in place of the mean. The engine then *decides on a learned judgement of its own search*, and could be taught again after each net.
- **Why it is not the closed idea.** "Search statistics correct the net" (+0.5 points, bar 5) read tables shared by all nodes of an alpha-beta search and was measured beyond quiescence and hash. Alpha-beta returns a minimax score that carries no lag. Here the record is the node's own tree, and the mean is known to be biased.
- **Who did it.** [MCTSnets](https://arxiv.org/abs/1802.04697) learned the backup itself, for the puzzle Sokoban with tiny searches (abstract and extracts read). I have not found a learned backup in a CPU chess engine. The likely reason: with big nets on a graphics card there are few visits a node, so little record to read. We have a hundred times more.
- **Ceiling test, under a day.**
  1. The log of idea 2, all columns together in a small fitted model. **Closed if it takes less than 10% off the squared error of the mean** on held-out games (control: records swapped between nodes with equal mean).
  2. Whatever step 1 says, games with a partial oracle say what 10% is worth: when a node reaches 64 visits, its mean is moved **5%** of the way (which takes 10% off) towards the value from a private search of 1,024 simulations by the *same* engine, free, 16,000 simulations a move, 400 games; the control gets another node's shift.
     About 15 to 30 core-hours. **Closed if the upper end is under +40.** A bigger share (20%) is played only to check that the apparatus works.
- **Strongest reasons against.** Question 58: an alpha-beta of 300 nodes put in at such nodes, for free, lost 80 Elo, though it repaired losing positions offline. A foreign value with other errors than its siblings' does harm, and a learned correction may do the same. And in Rustduck learned rules with good offline accuracy lost in play, twice.
- **Odds (guess):** useful gain (+5 to +25) 15%, leap (+50) 4%. Full attempt if both steps pass: about a week of work, a few core-days for the log, minutes of training on a CPU.

**For Rustduck: none.** The table under question (b) says why. A leap there needs information that our nets do not share, and I found no source of it in this field that is cheaper than nodes.

## Looked good and is not

- **Ask a larger or second net only near the threshold** (cascades, early exit, "learning to defer"). Second net: measured above. Larger net: our ceiling study found that values within 50 of the threshold hold +73 of the +167, and in the stored nodes 40% of the quiet ones lie within 5 hundredths of beta. Under half of the gain for about 40% of the cost: no lever.
- **Training the net on the decision instead of the value** (decision-focused learning). Theory is against it when the model can represent the truth: plain fitting then learns *faster* ([Hu and others](https://arxiv.org/abs/2011.03030), [Elmachtoub and others](https://arxiv.org/abs/2304.06833)). It helps with crude models. Our own `M2`, `captures-s1` and position pilot failed.
- **Uncertainty-aware policy improvement** ([Oren and others](https://arxiv.org/abs/2610.01566), October 2026). A clean formula: trust each move's score by its own number of visits. Best of its variants in chess and 9x9 Go, with fixed nets, at 8 to 256 simulations, five seeds. At our counts the noise from few visits is gone where it matters, and Gumbel-type search was worse here. Read it again if a net is ever trained from our own searches.
- **Variance-aware PUCT** ([Weichart](https://arxiv.org/abs/2512.21648)): the paper's agents play small Atari-like games at 64 simulations. A student replication on chess puzzles found it **worse** in both nets and at every budget ([Lund](https://lup.lub.lu.se/student-papers/record/9249101)). Our spread per node is already in and the tune has just made it weaker.
- **Exploration formulas found by enumeration** ([Cazenave](https://www.lamsade.dauphine.fr/%7Ecazenave/papers/AutomaticDiscoveryOfExplorationTermsICGA.pdf)): 800 games a formula, and by his own table agreement with a long search hardly tells which formula wins. The same trap as our offline screens.
- **Best-arm identification and optimal budget allocation at the root.** Theory is for independent arms and stationary rewards; tree tests are tic-tac-toe or artificial. Perfect placement of nodes was worth only 4.6% of the nodes in our own best-first study.
- **Verifiers and process reward models.** The sober papers of 2025 say that search guided by an imperfect judge loses its lead as the budget grows ([Yu and others](https://arxiv.org/abs/2502.00271)) and does not clearly beat plain sampling ([Cinquin and others](https://arxiv.org/abs/2510.20272)). A warning, not a method: their judge is weak and their trees tiny.
- **Stopping rules, value of information, time use:** three closed studies here; I found nothing that changes the signal, only the rule on top of it.
- **Tuning and testing:** nothing beyond the review of 30 December. The Monte Carlo tune should follow its item 5 (state what a cheap measure is worth in games) before 16,000-simulation screens decide anything at long time controls: growth of exploration is a setting whose best value *must* depend on the node count.

## Everything read

"Parts" = method and results sections by search and extract; "abstract" = that only. No paper was read word for word.

| Source | Read | What is wrong with it for us |
|---|---|---|
| Shah, Xie, Xu, [non-asymptotic analysis of tree search](https://arxiv.org/abs/1902.05213) | introduction, main statements | Worst-case rates; no net prior; constants unusable |
| Grill and others 2020, [search as regularised policy optimisation](https://arxiv.org/abs/2007.12509) | parts | Gains at 5 simulations, gone at 50 |
| Painter and others 2023, [Boltzmann exploration](https://arxiv.org/abs/2404.07732) | parts | 100 games a pair; its searches ran 4 to 5 times the trials of its PUCT |
| Xiao and others 2019, [maximum-entropy planning](https://papers.nips.cc/paper_files/paper/2019/file/7ffb4e0ece07869880d51662a2234143-Paper.pdf) | extracts | Lost clearly to PUCT in Painter's Go table |
| Dam and others 2022, [power-mean and regularised backups](https://arxiv.org/abs/2202.07071); 2023, [optimal transport](https://arxiv.org/abs/2309.10737) | extracts; abstract | Backup family closed here |
| Oren and others 2026, [optimal policy improvement](https://arxiv.org/abs/2610.01566) | parts | Up to 256 simulations |
| Oren and others 2025, [epistemic tree search](https://arxiv.org/abs/2210.13455) | abstract | Needs a forecast of the net's error, which failed here |
| Weichart 2025; Ahlqvist and Näslund Cuesta 2026 | parts; most | See above |
| Cazenave 2026, exploration terms | parts | 128 to 1,024 descents in Go |
| Ugadiarov and others 2026, [budget-scalable tree search](https://arxiv.org/abs/2603.21162) | method, results | Tiny trees; halving closed here |
| Yu and others 2025; Cinquin and others 2025, limits of verifier-guided search | abstract, introduction; abstract | See above |
| Khalaf and others 2025, [reward hacking at inference](https://arxiv.org/abs/2506.19248) | abstract | Cure: pick a smaller n; ours is set by visits |
| Gao and others 2022, [over-optimisation of reward models](https://arxiv.org/abs/2210.10760) | parts | Best-of-n, no tree |
| Snell and others 2024, [test-time compute](https://arxiv.org/abs/2408.03314) | abstract | Budget by difficulty: our clock signals explain nothing (R² 0.005) |
| Schultz and others 2024, [board games with language models](https://arxiv.org/abs/2412.12119) | results | 2,000 simulations at most; loose Elo scale |
| Jones 2021, [scaling laws in Hex](https://arxiv.org/abs/2104.03113); Neumann and Gros 2022, [the same for AlphaZero](https://arxiv.org/abs/2210.00849) | parts; abstract | Up to 512 nodes |
| Wang and others 2023, adversarial policies; Lan and others 2022, [perturbations](https://arxiv.org/abs/2211.03769) | parts; extracts | Explains the limit, offers no cure but training |
| Ramanujan and others 2010 | parts | Weak heuristic, no policy |
| Khandelwal and others 2016, [backup strategies](https://www.cs.utexas.edu/~eladlieb/ICML2016.pdf) | abstract | One-player planning |
| Li and Lim 2020; Hashimoto and others 2011 | experiments; search extract only | See idea 2 |
| Kaufmann and Koolen 2017, [best-arm tree search](https://arxiv.org/abs/1706.02986); Li and others, [optimal computing budget](https://arxiv.org/abs/2009.12407) | extracts | See above |
| Nguyen and others 2024, [Bayesian budget with priors](https://arxiv.org/abs/2402.05878); Gupta and others, [correlated arms](https://arxiv.org/abs/1911.03959) | abstracts | Need the correlation to be known |
| Sezener and Dayan 2020, [value of computation](https://arxiv.org/abs/2002.04335) | extracts | Uses correlated leaves well, in toy trees; value of information closed here |
| Lan and others 2019, [several nets in one search](https://arxiv.org/abs/1905.13521) | abstract | Question 60 closed the small policy |
| Smith and Winkler 2006, [the optimiser's curse](https://gwern.net/doc/statistics/decision/2006-smith.pdf); van Hasselt 2010, [double estimator](https://papers.nips.cc/paper_files/paper/2010/file/091d584fced301b442654dd8c23b3fc9-Paper.pdf) | search extract; abstract | The double estimator needs two independent estimates: ours correlate 0.92 |
| Angelopoulos and others, [conformal risk control](https://arxiv.org/abs/2208.02814) | abstract | Chooses a constant; games choose it better |
| Hu and others 2020; Elmachtoub and others 2023 | introductions | See above |
| Abe and others 2022, [are ensembles necessary?](https://arxiv.org/abs/2202.06985); Kondratyuk and others 2020, [small ensembles](https://arxiv.org/abs/2005.00570) | abstract, extracts | They disagree about cost; our own correlation settles it for us |

Not found or not opened: Willemsen and others 2021 on value targets (the file would not load; belongs to the training review), Xie and Liu on recent simulations.

## Where I am unsure

- The visits table uses a crude renormalisation of the flattened prior and one fixed gap. The direction is safe, the factor of five is not.
- The 16% shared error comes from Rustduck's alpha-beta trees, with about six sampled nodes a search. The Monte Carlo engine's leaves are other positions with another mix of nets.
- The correlation of 0.92 is between two nets of our own making. A net trained on other data may be less alike, but Leela-labelled nets are not free for release, and an average still costs two evaluations.
- The four-thread table mixes two versions of our threaded search (questions 62 and 69) and two clocks; the line through it is a rough check, no more.
- Core-hours are scaled from 7 s a game at 16,000 simulations and assume that time grows in proportion. The oracle games of the big bet depend on how many nodes reach 64 visits, which I did not measure.
- All odds and expected Elo are judgement.
