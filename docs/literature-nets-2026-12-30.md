# Nets and training data: what the literature says for us (30 December 2026)

Reading only: nothing was trained, played or run on CI. Two small counts were made on files already in the repository and its branches (marked "counted"). No engine or trainer source of others was read; code blocks in public
documents were removed before reading. **E** = evidence (theirs or ours), **G** = my guess. Elo ranges are 95%.

## 1. Good data: the answer

**A few hundred million new positions, added to the pool, cannot be noticed.** The pool holds 21.2 billion; 300 million is +1.4%.

| What we measured (E) | Elo |
|---|---|
| Three times the unique data, same training, 1/10 scale | +19.5 ± 8.3, about 12 a doubling |
| Three times the unique T80, full scale | +5.3 ± 3.9, about 3 a doubling |
| 609M more of our own data, 1/30 scale | −4.5 ± 8.3 |
| Fifteen matched data or label pairs, small nets (captures left out) | their results scatter by 3.2, and game noise alone gives 3.0 |

At 3 to 12 Elo a doubling, 300M is worth **0.1 to 0.2 Elo as bulk**. Use it where it is not bulk:

1. **2 to 5 million held out** as a clean test set with deep labels, whole games (idea 5).
2. **The rest in the last low-rate stage only,** where it can be a quarter of what is read (idea 3).
3. **Generate it two ways** at the same CPU cost, so the batch also answers a question (idea 6).

What to look for in data, strongest evidence first:

- **More independent games, not more positions of the same games.** AlphaGo's value net learned the results by heart when fed whole games (error 0.19 in training, 0.37 on test); with one position from each game, 0.226 and 0.234 (E). We record about 80 a game.
- **Repeats cost us more than language models lead one to expect.** Their law makes three passes worth about 2.9 fresh ones; ours lost 19.5 Elo. Recommender models have our shape (huge sparse first layer, small dense end) and
  often get worse from the second pass on, and sparsity is named as a cause (E). A full run of ours reads each position 5.8 times. That memorised game results are the cause here is a guess, and cheap to check (idea 4).
- **The right kind of position beats the number.** In a December 2026 paper on tiny chess nets, another source of positions gave +144 Elo and ten times as many of the same −3 (E, 16,000 weights, no search).
- **Do not chase hard, sharp or tactical positions.** Tripling their weight there gave +2 points on puzzles and **−37 Elo**; our captures net lost 64. High-loss selection picks noisy labels. Across coreset papers random choice is a strong baseline, and at a
  fixed budget the gains of loss-based selection vanish (E). Our loss-selected arms were 1% worse. Closed.
- **Remove exact duplicates.** Sampling chess positions as often as they occur, instead of once each, took puzzle accuracy from 83% to 50% in ChessBench (E, human games, extreme case). We have never counted ours; T80 has a quarter of its positions in the opening (idea 7).
- **Deeper labels: weak case.** Ten times the label time gave nothing in ChessBench; 20,000 nodes barely moved our loss. The arithmetic agrees: with half the target the game result, the result carries roughly 30 times
  the noise variance of our 5,000-node score (my estimate). Theory says label more positions once, not fewer ones better, when labels are already decent. What deep labels could still remove is our net's own repeated errors. My odds that a deep-label net passes +12: 15%, not 35%.
- **Curricula** help only with short training or noisy labels (E). The useful stage is the last one. **Mix of phases and sources:** five arms and the material mix say settled; leave it.

**How to know before a full training.** Games on a matched 1/10 net remain the only proven test. Two corrections to what we believe about loss:

- "Loss predicts games badly" is partly unfair for data. Recomputed from `net-gain-1229` (counted): for the fifteen data and label pairs *no* measure can work, because there was no difference to find. Without relation nets and the captures net, loss leaves 7.9 Elo of scatter
  and a clean measure (error against deep outside values, "M0") 7.6. **Neither has been tested on data arms with known large effects; we own such nets** (idea 5).
- **Why squared error is hard to beat.** A cutoff goes wrong only if the bound lies between the net's value v and the truth t, and then costs |t − bound|. If bounds are spread evenly around there, the mean cost is density × (t − v)²/2: **squared error itself.** Stand-pat and
  reverse futility are such cutoffs, and our figures agree (error −13%, cost −15%). So a decision-shaped loss can only add a weight for how often bounds fall near a kind of position. The decision-focused papers say the same: large gains for a wrong model class, none for a flexible one.

## 2. Size: the answer

**1,024 columns with 512 relation columns is about right or still slightly too wide. Next test narrower, not wider. Data does not limit the width.**

A wider layer pays while a step gains more at equal nodes than its time costs (76 Elo per doubling of time):

| 1,024 to 1,536 columns (E, our games) | gain at equal nodes | gain at 10+0.1 | so the time cost |
|---|---|---|---|
| without relations, full scale | +43.8 | +21.3 | 22: **wider paid** |
| with relations, 1/10 scale | +7.6 | −16.8 | 24: **wider lost** |

- Relations took over work the width used to do, so the best width moved down. Whether it stops at 1,024 has not been tested. If half of today's time a node grows with the width (fits the 24 above), **768 saves about 15 Elo of time and 896 about 7** (G); 768 wins if it loses less than 15 at equal nodes.
- **Data:** 89M weights (50M piece rows, 38M relation rows) against 21.2B unique positions is about 240 a weight. Small language models want about 190, larger ones about 20. Rare rows are the exception, not the width.
- **Scaling laws for games:** strength at equal search grows by about 106 Elo per doubling of weights (Connect Four, Pentago), about 110 for tiny chess nets without search; training compute 66 (the same two games) to 150 (Hex). All with dense nets, far from saturation, and none counts time
  a move. The nearest case to ours, Rapfi (Gomoku, updated step by step, alpha-beta), found its largest net **no better than the medium one on the clock**, blaming update cost.
- **Mixture designs** gain less the larger the base net; our king and material blocks already are one (+12 in all). Two nets by game phase: +120 in one paper, but against a weak shared net.

**The same value for less cost,** in order of evidence: fewer active rows (idea 2); narrower columns (idea 1); bytes instead of words (done). Weak: distillation (it helps when data or training is short, ours is not), low-rank layers (our time is in row additions, not in
matrix products), weight pruning (saves file size; a row with holes costs the same to add), early exit and lazy evaluation (−10.5 ± 10.6 here; deciding without relations settles 9% of evaluations).

## 3. Ten ideas, by expected Elo per card-hour

**Power, for every "1/10 arm" below.** 4,000 games: ±6 (sd 3.1); with about 2.5 for the seed, sd 4. A bar of +6 passes a true 0 in 7% of tries, a true +3 in 23%, +6 in 50%, +10 in 84%. Two seeds and 8,000 games: 3 / 18 / 50 / 89%. So one arm finds +10 and not +3.
Bars are on the point estimate with the lower end above 0. One arm with relations is 3.5 to 5 card-hours. Gains are guesses, already multiplied by the chance of success. Ideas 5 and 6 bring knowledge rather than Elo and are placed by judgement.

| # | Idea | Expected Elo (G) | Card-hours | Per hour |
|---|---|---|---|---|
| 1 | 768 columns | +3 | 4 | 0.7 |
| 2 | Fewer relation rows | +2.5 | 4 to 5 | 0.5 |
| 3 | New games in the last stage only | +1.5 | 6.5 | 0.25 |
| 4 | Less noisy results where data repeats | +1.5 | 5 to 6 | 0.25 |
| 5 | Clean test set, checked on nets with known differences | none itself; saves arms | 0 | – |
| 6 | More games for the same CPU time | +0.5 | 1.5 | 0.3, unsure |
| 7 | Duplicates in T80 | +0.5 | 0, then 4 | 0.15 |
| 8 | Error exponent above 2 | +0.5 | 4 | 0.1 |
| 9 | Weights by cost of the decision | +0.3 | 0, then 4 | 0.1 |
| 10 | Muon for the small layers | +0.3 | 4 | 0.1 |

### 1. 768 columns, still 512 with relations
- **Shown:** section 2; [Rapfi](https://arxiv.org/abs/2503.13178), [Neumann and Gros](https://arxiv.org/abs/2210.00849). The original [NNUE paper](https://github.com/asdfjkl/nnue) also chose its size by speed.
- **Carries over?** The principle yes, their numbers no. **Tried:** narrower nets were closed on 22 December, without relations. That closing no longer holds: 1,024 won with them.
- **Test:** one 1/10 arm against `h1024-rel512c`. First 4,000 games at 100k nodes: below −15, closed. Then 4,000 at 10+0.1: **bar +6**; between 0 and +6 a second seed; then 60+0.6, because wider nets gain at longer times. Engine: another width, plus a neuron-order refit.

### 2. Fewer relation rows
- **Counted** on 7,862 positions from our search trees: 21.5 active relations a side. **8% are pure repeats:** if a rook attacks a queen along a file, the queen attacks the rook, so both rows are always on together; in the shipped net both hold the same numbers. **Another 15% are our own king
  guarding its own men;** king blocks and piece rows largely say that already, and its most common kind, king guards pawn, has the smallest weights of all kinds (mean 7.7, against 15 to 30 for most).
- **Shown:** Stockfish's [trainer document](https://github.com/official-stockfish/nnue-pytorch/blob/master/docs/nnue.md) describes leaving out such repeats in its own attack inputs. No Elo given.
- **Tried:** no. Plan row "Threat net speed" asks for exactly this count by kind.
- **Test, no card:** count *changed* rows by kind first; kings move seldom, so their share of the work may be well under 15%. The repeats need no training: load one row and add it twice (the sum does not fit a byte in nearly all pairs). Same play, worth about 1% of time.
- **Test, card:** a 1/10 arm without both groups, best made part of the arm through one blocker, whose cost it offsets. Adding rows is about 13 to 15% of search time on AVX2, so at most about 3.5% time, 3 to 4 Elo. **Bar: at least −2 at 100k nodes over 8,000 games** (a true 0 passes in 82%, a true −5 in 9%), and time a node down 2.5% or more.

### 3. The new games in the last stage only
- **Shown:** other engines' last stages +11.7, +6.9, +2.4 (`docs/data-practice-2026-12-27.md`); KataGo trains on a window of recent games that grows more slowly than its data ([paper](https://arxiv.org/abs/1902.10565)); with data close to the target and data further away, one tuned weight for the
  close part beats plain pooling ([Jain and others](https://arxiv.org/abs/2402.04376)).
- **Tried:** the low-rate stage itself, +4.0 [−0.1, +8.1]. Short fine-tunes on new data only lost 22 (gen 4); starting warm and then training on new data is known to generalise worse ([Ash and Adams](https://arxiv.org/abs/1910.08475)). **Different:** full-size net, tiny rate, old data kept.
- **Test at full scale, no 1/10 gap:** from the finished net's checkpoint before its last 6.4B-sample stage, two copies of that stage: today's mix, and a quarter new games. 3.2 h each. **Keep that checkpoint when the running full net ends (31 December).** 300M positions are then read about 5 times. **Bar +5 at 10+0.1 over 8,000 games;** upper end under +3 closes it.

### 4. Less noisy results where data repeats
- **Shown:** [AlphaGo](https://doi.org/10.1038/nature16961) (above); [one-epoch overfitting](https://arxiv.org/abs/2209.06053) in click prediction and [a cure](https://arxiv.org/abs/2305.19531); replacing a drawn label by a good estimate of its probability lowers variance, at the price of the estimator's bias ([Menon and others](https://arxiv.org/abs/2005.10419)).
- **Tried:** WDL-skip (+6 to +14, the same idea in crude form); less result weight (lost 27: results hold truth the scores lack); blending the *score* half with our net (+3.8 [−0.4, +8.0]). **Different:** the *result* half, and the estimate comes from a net that never saw that game.
- **Free check first:** the shipped net's loss on positions it trained on and on unseen games of the same source and age, result half and score half apart. **Go on only if the result half is at least 1% better on seen games,** interval above 0.
- **Test:** two small nets on results only, each trained on half of the *games*, each scoring the other half. Target: half the raw result, half this estimate. One arm on a third of the unique data read three times (the setting that lost 19.5) against `sub102`. **Bar +6.** Passing there justifies an arm on the normal pool.

### 5. A clean test set, checked on nets whose difference is known
- **Shown:** small proxy runs can rank data wrongly; a very low learning rate raised rank agreement to above 0.95 over 23 recipes ([ICLR 2026](https://arxiv.org/abs/2512.24503), language models). Model error and control reward correlate between −0.06 and 0.59 ([objective mismatch](https://arxiv.org/abs/2002.04523)).
- **Tried:** M0 to M3 on 10,000 to 31,000 positions. M0 got the captures net's sign right, the tree-node measures M1 to M3 got it badly wrong (21% "better", −64 Elo). M0 has no proven skill on data yet.
- **Test, no card:** 100,000 quiet positions from new whole games, own and T80 kinds apart, deep values by two outside engines as judges only. Score nets with known data effects: `sub102` −19.5, no WDL-skip −13.4, `len15` +18.1, T80 only −27.6 and own only −13.9 (1/30 scale), lambda 0.1, captures −64. Write forecasts first.
  **Use it as a filter if all pairs beyond 12 Elo have the right sign and the scatter is at most 6.** With seven pairs that is a check, not proof. It would drop clear losers; it cannot approve +3.

### 6. More games for the same CPU time
- **Shown:** KataGo searches a quarter of its moves fully, records only those and plays the rest fast; without this it needed 1.37 times the training. [Go-Exploit](https://arxiv.org/abs/2302.12359) gains from more independent results too. Part of KataGo's gain is for its move policy, which we do not have.
- **Tried:** no. **Arithmetic:** 5,000 nodes on every fourth ply and 1,000 on the others is 8,000 nodes a recorded position instead of 5,000: 0.6 times the positions, about 2.5 times the games. Weaker play between adds noise to results; that is the risk.
- **Test:** make the coming batch in two halves of equal CPU time. Two 1/30 nets on each half alone (about 45 min each), 4,000 games. **Bar +8** (a true 0 passes in 2%, +10 in 69%). It measures data-starved nets, so a pass only fixes how we generate from then on.

### 7. Duplicates in T80
- **Shown:** [ChessBench](https://arxiv.org/abs/2402.04494) table A2 (above); for repeated text, damage peaks near a hundred repeats of a small part ([Hernandez and others](https://arxiv.org/abs/2205.10487)). **Tried:** never counted.
- **Test, no card:** hash 200M T80 positions from one month, count how often each occurs, by piece count. **An arm only if at least 5% of positions belong to boards seen 10 times or more.** Then keep up to four copies, each with the mean result of all. Bar +6.

### 8. Error exponent above 2
- **Shown:** Stockfish's trainer document reports good results with an exponent above 2, without a measurement. **Tried:** no record found. **Against:** the argument in section 1 favours 2 exactly; an exponent above 2 also gives more weight to large, often noisy errors.
- **Test:** one arm with a value of our own choice, scale matched before games. Bar +6; no second value after a fail.

### 9. Weights by cost of the decision
- **Shown:** weighting the error by a first model's regret cut regret by 30 to 60% for a linear model on a curved problem and did little for a flexible one ([Lawless and Zhou](https://arxiv.org/abs/2211.05116)); value-aware model losses go wrong unless smoothed and end where squared error ends when capacity suffices
  ([VaGraM](https://arxiv.org/abs/2204.01464)).
- **Tried:** picking costly places, +22.6 over random with *free* answers; captures and search positions failed in training.
- **Free check:** from the logged nodes of `net-gain-1229`, density of bounds within 5 points of the truth by kind of position (material, score, hanging piece). **If the weights differ by less than a factor of 2 over 80% of nodes, close it.** Otherwise one arm, weights held between 0.5 and 2, bar +6.

### 10. Muon for the small layers
- **Shown:** +16 Elo in the [tiny chess paper](https://arxiv.org/abs/2612.45989) (transformer blocks, one seed, about its noise); a recommender study keeps AdamW for the sparse table ([MuonRec](https://arxiv.org/abs/2603.00416)), so for us it would touch only a sliver of the net. **Tried:** no. **Test:** one arm, bar +6. Last for a reason.

**Order I would run:** the free checks of 2, 4, 5, 7 and 9 now on CPUs; generate the batch as in 6; then on the card 1, then 2 inside the arm through one blocker, then 3 on the finished full net.

## 4. Everything read

**M** = most of the main text; **P** = the parts named or relevant to the question, searched in the full text; **A** = abstract or a search summary only.

| Source | Read | Verdict |
|---|---|---|
| [Tiny chess networks](https://arxiv.org/abs/2612.45989), Dec 2026 | M, table of 36 failures | Most useful new paper: position source over count, sharp weighting hurts, extra training-only heads "always worse", look-ahead targets −5 to −51 |
| [ChessBench, Ruoss and others](https://arxiv.org/abs/2402.04494) | M, tables 2, A2 | Duplicates hurt; 10x label time gives nothing |
| [Scaling laws, Connect Four and Pentago](https://arxiv.org/abs/2210.00849) | M | About 106 Elo per doubling of weights, 66 of training |
| [AlphaZero and Zipf's law](https://arxiv.org/abs/2412.11979) | P | Large nets can get worse by fitting many trivial late positions; a reason not to add won endings |
| [Scaling laws in Hex](https://arxiv.org/abs/2104.03113) | M | 10x training replaces about 15x search |
| [Rapfi, Gomoku](https://arxiv.org/abs/2503.13178) | M | Nearest to our case; larger stops paying on the clock |
| [NNUE, Nasu, English translation](https://github.com/asdfjkl/nnue) | P, sections 2.5 to 3 | Size set by speed; no data advice |
| [Stockfish trainer document](https://github.com/official-stockfish/nnue-pytorch/blob/master/docs/nnue.md) | P, prose only | Repeated attack rows, exponent; factoriser matters early only |
| [KataGo paper](https://arxiv.org/abs/1902.10565) | P, sections 3, 5.2, table 2, App. C | Fast and full searches; growing window |
| [KataGo methods](https://github.com/lightvector/KataGo/blob/master/docs/KataGoMethods.md) | P, four sections | Sampling by *policy* surprise works; the author calls the value version unproven |
| [AlphaGo](https://doi.org/10.1038/nature16961) | P, value network | One position a game |
| [Proper NNUE dataset](https://arxiv.org/abs/2412.17948) | M | Quiet filter we already have; Chinese chess against a piece-square baseline, no ablation. Nothing new |
| [TreeStrap](https://proceedings.nips.cc/paper_files/paper/2009/file/389bc7bb1e1c2a5e7e147703232a88f6-Paper.pdf) | P, method, table 2 | +795 for learning from all tree nodes, but a linear evaluation from random weights; our 22% share of search positions failed |
| [TDLeaf](https://arxiv.org/abs/cs/9901001) | P | Superseded; our look-ahead labels failed offline |
| [Giraffe](https://arxiv.org/abs/1509.01549) | contents only | Nothing beyond the December note |
| [Value targets, Willemsen and others](https://ir.cwi.nl/pub/30870) | P, targets and results | Search value beats raw result; we blend already |
| [Go-Exploit](https://arxiv.org/abs/2302.12359) | P | Supports idea 6 |
| [Approximate value iteration in self-play](https://arxiv.org/abs/2609.09094) | P | One-ply targets do well on small solved games; ours are far deeper |
| [Sampling in expert iteration](https://arxiv.org/abs/2006.00283) | P | Mixed results over 14 games; no reason for priority sampling |
| [Comparison training, Chinese chess](https://arxiv.org/abs/1801.07411) | M, to section V.C | Learning from move choice beat *hand* tuning; ordering error did not predict our Elo. Not now |
| [Chess transformer](https://arxiv.org/abs/2409.12272), [Chessformer](https://arxiv.org/abs/2605.19091) | P | GPU nets; error head already tried in kind |
| [AlphaVile, input features](https://arxiv.org/abs/2304.14918) | P, tables 4, 5 | Inputs +97, win/draw/loss and plies head +33, in large nets with tree search. The tiny-net paper found the opposite for heads; not worth an arm |
| [Experts by game phase](https://arxiv.org/abs/2401.16852) | P, table 1 | We have blocks and output buckets by material |
| [PAWN](https://arxiv.org/abs/2604.15585) | P | Not relevant |
| [Beyond power laws by pruning](https://arxiv.org/abs/2206.14486) | P, theory, figures 1, 3 | Keep hard examples only with plenty of clean data; ours have noisy labels |
| [Data diet](https://arxiv.org/abs/2107.07075) | P | The highest-error examples are best left out when labels are noisy: supports WDL-skip |
| [RHO-loss](https://arxiv.org/abs/2206.07137) | P | 18x faster on web images; see next row |
| [No train, no gain](https://arxiv.org/abs/2307.06440) | P, tables 3, 4 | At equal time every selection method was worse than plain training. **Not worth trying** |
| [DeepCore](https://arxiv.org/abs/2204.08499), [repeated random sampling](https://arxiv.org/abs/2305.18424) | P | Random is a strong baseline; fresh random subsets beat 22 pruning methods. **No coresets** |
| [Data-constrained language models](https://arxiv.org/abs/2305.16264) | P, law and figure 5 | Up to 4 passes nearly free there; not here |
| [Learning from repeated data](https://arxiv.org/abs/2205.10487) | P | Rare but heavy repeats do most damage |
| [One-epoch overfitting](https://arxiv.org/abs/2209.06053), [multi-epoch cure](https://arxiv.org/abs/2305.19531) | P | Our shape of net; resetting the table each pass suits their nets, not a 40 h run |
| [Recommender scaling](https://arxiv.org/abs/2208.08489), [embedding collapse](https://arxiv.org/abs/2310.04400) | P | More data helps, wider tables hardly |
| [Chinchilla](https://arxiv.org/abs/2203.15556), [MiniCPM](https://arxiv.org/abs/2404.06395) | P | Source of 20 and 190 a weight |
| [Explaining scaling laws](https://arxiv.org/abs/2102.06701), [Wukong](https://arxiv.org/abs/2403.02545), [µTransfer](https://arxiv.org/abs/2203.03466) | A | Background; µTransfer matters only if we change width by a lot |
| [Routed models](https://arxiv.org/abs/2202.01169) | P | Gains of experts shrink as the base grows |
| [Real and surrogate data](https://arxiv.org/abs/2402.04376) | P | One tuned weight for the close data; basis of idea 3 |
| [Can small runs guide data choice](https://arxiv.org/abs/2512.24503) | P | Low-rate proxies; worth remembering if 1/10 arms ever mislead |
| [DataComp](https://arxiv.org/abs/2304.14108), [RegMix](https://arxiv.org/abs/2407.01492), [selection via proxy](https://arxiv.org/abs/1906.11829) | P | Small scale ranks data when differences are large; ours are not |
| [When do curricula work](https://arxiv.org/abs/2012.03107) | P | Only short or noisy training |
| [Warm starts](https://arxiv.org/abs/1910.08475) | P | Explains our lost fine-tunes |
| [Label once](https://arxiv.org/abs/1712.04577), [robust to label noise](https://arxiv.org/abs/1705.10694) | P | More positions over better labels; noise acts like a smaller batch |
| [Why distillation helps](https://arxiv.org/abs/2005.10419) | P | Basis of idea 4; a badly calibrated teacher hurts |
| [Patient teacher](https://arxiv.org/abs/2106.05237), [distillation scaling laws](https://arxiv.org/abs/2502.08606) | P | Distillation wins only below a data and compute limit |
| [Stop regressing](https://arxiv.org/abs/2403.03950) | P | Bins instead of a number: in ChessBench +1.2 points on puzzles, ranking 0.240 to 0.257. Costs an output layer of many bins at every node. Not for us |
| [Heteroscedastic pitfalls](https://arxiv.org/abs/2203.09168) | A | Our uncertainty heads gained 0 in three forms. Closed |
| [Smart predict, then optimize](https://arxiv.org/abs/1710.08005), [survey](https://arxiv.org/abs/2307.13565), [melding](https://arxiv.org/abs/1809.05504) | P | Pay when the model class is wrong; can lose when it is right |
| [Reweighting by regret](https://arxiv.org/abs/2211.05116) | M | Simplest form; idea 9 |
| [Cost-sensitive decision learning](https://arxiv.org/abs/2605.18005), [VaGraM](https://arxiv.org/abs/2204.01464), [value equivalence](https://arxiv.org/abs/2011.03506) | P | Same message |
| [TaskMet](https://arxiv.org/abs/2312.05250) | A | Not needed after the above |
| [Objective mismatch](https://arxiv.org/abs/2002.04523) | P | Loss and reward part ways when data covers more than the used region |
| [Action gap](https://arxiv.org/abs/1512.04860), [dueling nets](https://arxiv.org/abs/1511.06581), [calibrated ranking](https://arxiv.org/abs/2211.01494) | P | For nets that score moves. **Not worth trying** in a value net |
| [Weight averaging](https://arxiv.org/abs/1803.05407), [EMA](https://arxiv.org/abs/2411.18704), [model soups](https://arxiv.org/abs/2203.05482) | P | Replaces the last low rate, which we have; our averages gained 0.00001. **Not worth trying** |
| [Linear decay](https://arxiv.org/abs/2310.07831) | A | Slightly over cosine; too small to see |
| [Muon in recommenders](https://arxiv.org/abs/2603.00416) | P | Idea 10 |
| [Variance in benchmarks](https://arxiv.org/abs/2103.03098), [seed 3407](https://arxiv.org/abs/2109.08203) | P | Vary seed and data order together; training longer does not shrink seed spread |
| [State of sparsity](https://arxiv.org/abs/1902.09574), [RigL](https://arxiv.org/abs/1911.11134), [structured matrices](https://arxiv.org/abs/2406.06248) | P | Sparse beats small-dense per weight, not per vector instruction. **Not worth trying** |
| [Leela blog on Q targets, 2018](https://draft.lczero.org/blog/2018/10/understanding-training-against-q-as), [Transformer progress](https://draft.lczero.org/blog/2024/02/transformer-progress) | A | Mean of result and search value; we do that |
| [Training write-up, Prokopakop](https://slama.dev/prokopakop/nnues-and-where-to-find-them/) | P, summary by a small model | 32% of 500M self-play positions unique; removing repeats stopped overfitting. One hobby engine |

**Not readable:** the Kaggle winner's page came back empty (known through the note of 11 December); the endgame study of Leela (404); the Springer copy of Willemsen (refused, the institute's own copy was used).
**Little found:** small attention inside an alpha-beta net and quantisation-aware training for such nets have no paper with games; lazy evaluation has none either. Sharing between perspectives and output buckets are described, not measured.

## 5. Where I am unsure
- The time model for 768 columns is one straight line through two match results; caches could make it better or worse.
- "Results are memorised" is an inference from others' nets and our lost 19.5 Elo; fresh data may simply cover more boards. The free check of idea 4 tells them apart.
- Rounded 1/10-scale results stand behind both halves of the size argument with relations; the gap between widths could grow in a full training, as it did not without relations (+32.9 at 1/30, +32 at full).
- The squared-error argument assumes bounds spread evenly near the truth. Close to the root score they are not.
