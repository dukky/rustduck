# Search literature for Rustduck, 30 December 2026

What do the papers on game-tree search still offer an engine at about 3730? Read against main at `78d5b555`. Reading only: no games, builds or queue entries.
**Shown** means a paper or our own log measured it. **Guess** means my judgement. Elo is self-play unless said otherwise; the CCRL list gets about a third of it.

## The answer

1. **I found no published search idea likely to be worth 10 Elo to us.** What the papers measured as large is already in the engine, or was tried here and closed. The best open leads are worth about +1 to +3 each (guess).
2. **Four leads have had no proper test here, so they come first:**
   - **Carry fractions of a ply down the line.** We compute reductions in 1/1024 ply, then round at every move and forget the rest. The papers on fractional plies add it up along the path.
   - **Reduce our own moves more when ahead, less when behind.** The theory depends on who is winning. Our test 82 left that out.
   - **Scale all margins by how wrong the evaluation has been in this search.** KataGo's version of this idea, one scale for the whole search, helped in Go. We only tried a scale per node.
   - **Prune by how many good alternatives the line still has.** The one signal I found in the pruning papers that our search never looks at.
3. **Most published gains are too noisy to rank by.** Typical matches were 100 to 300 games (table below), often against programs without late move reductions. I trusted mechanisms, not sizes.
4. **Best-first search is not a missed chance.** The largest comparison I found (22 games, 2025) favours it overall, but **in chess its own table puts a selective alpha-beta first**. That agrees with our closed studies of 28 and 29 December.
5. **Learned search control has little recent support in alpha-beta.** I found no paper from 2018 to 2026 with a timed gain over a modern alpha-beta engine. Our own attempts lost or came out level.

**What I would do:** the test of idea 1 (4,000 games), then idea 2 (8,000 games). Do the count for ideas 5 to 7 in one instrumented run when a server is idle. If ideas 1 to 4 all fail, stop looking for search rules in the literature and leave the effort with nets.
All eight together are worth perhaps +3 to +6 in self-play, so 1 to 2 list points (guess).

**Against our known weak spots:**
- *The tree branches too much:* the papers' cures are reductions and pruning we already have. Ideas 5 and 6 are the only ones left that would save nodes without searching less carefully.
- *Weaker at short time controls:* I found nothing in print that addresses it beyond speed.
- *The net acts mostly through standing pat and reverse futility:* ideas 3 and 4 change exactly those bounds, without needing a forecast for a single node, which failed here.

### How large were the published gains really?

95% intervals computed here from the reported scores. Where draws were not reported I assumed 35% for chess and about 2% for Lines of Action.

| Paper | Match | Score | Elo |
|---|---|---|---|
| Multi-cut (2001) | 320 games, four time controls pooled | 54.5% | +32 [+1, +63] |
| Variable null-move bound (2000) | 100 | 55.5% | +38 [−16, +95] |
| Verified null move (2002) | 100, against a smaller reduction | 68.5% | +135 [+81, +196] |
| RankCut (2006) | 124 | 62% | +85 [+48, +124] |
| Multi-ProbCut in chess (2003) | 64, the best of 16 settings | 59.4% | +66 [−1, +139] |
| Realisation probability, shogi (2002) | 200 | 70.5% | +151 [+102, +207] |
| Realisation probability, Lines of Action (2008) | 600 | 62.5%, enhanced 72.2% | +89 [+61, +118], +166 [+136, +197] |

## The ideas, ranked by expected Elo for the effort

**How the tests are built.** An effect of +2 cannot be seen in one affordable match. So ideas 2 to 4 play the rule against its own *reverse*, which roughly doubles the effect, and idea 1 makes the suspected fault *worse* to see what it costs.
Expected half widths at 100,000 nodes a move, scaled from our ±5.8 at 4,000 games: ±4.1 at 8,000, ±2.9 at 16,000. Each bar is about two half widths from zero, and each test has three outcomes: pass, dead, inconclusive. A pass earns a normal timed gate, not a merge.
Machine time: 8,000 games take at most about 3.5 hours at the 2,400 games an hour the claims audit measured.

| # | Idea | Expected Elo (guess) | Odds of a merged gain (guess) | First cost |
|---|---|---|---|---|
| 1 | Carry fractions of a ply | +2 | 20% | 4,000 games, one constant |
| 2 | Reductions by side and by who is ahead | +2 | 15% | 8,000 games, about 15 lines |
| 3 | One scale for all margins, from this search's own errors | +1.5 | 12% | a log on one core, then 8,000 games |
| 4 | Prune by the alternatives left on the line | +1.5 | 10% | about 40 lines, 8,000 games |
| 5 | Look for a cutoff in the children's table entries | +1 | 8% | counting run, shared |
| 6 | Try the cheapest likely cutoff first | +0.5 | 5% | counting run, shared |
| 7 | Re-search in two steps | +0.3 | 3% | counting run, shared |
| 8 | Threads vote on the move | 0 on one CPU; +5 to +15 on eight threads | 30% | stored results, if they hold each thread's move |

### 1. Carry fractions of a ply down the line

- **Source.** [Björnsson and Marsland, Learning Search Control](https://web.archive.org/web/2012id_/http://webdocs.cs.ualberta.ca/~tony/RecentPapers/acc9.pdf) (2001); [Tsuruoka and others, realisation probability](https://static.aminer.org/pdf/PDF/003/086/468/game_tree_search_algorithm_based_on_realization_probability.pdf) (2002); [Winands and Björnsson, enhanced version](https://staff.ru.is/yngvi/pdf/WinandsB08a.pdf) (2008).
- **Shown.** Every move costs a fractional number of plies and the costs are *summed along the path*. Shogi 70.5% of 200 games, Lines of Action 62.5% of 600. In chess (Crafty, extensions only), learned fractional weights scored 54.25% of 200 games over hand-set ones, about +30, with an interval that crosses zero by my count.
- **Does it carry over?** Partly. Those programs had no late move reductions, so the large gains are already ours. What is left is the summing: with it, a term worth a third of a ply acts on every third move. Without it, it acts only where the total sits near a rounding edge.
- **What we have.** `LateQuiet::reduction` adds everything in 1/1024 ply, then `whole_plies` rounds once per move and drops the remainder. `lmr-fine-1223` moved the rounding to the end of the sum (level, −1.1 [−6.8, +4.6]) and is in main with the tune. `budget-search-1226` replaced all rules by a probability and lost 48.
  `tried.py` finds no test of carrying the remainder.
- **Ceiling test.** Round reductions to *two* plies instead of one, same average. If the loss grows with the variance of the rounding error (an assumption), going from steps of one to steps of two costs three times what today's rounding costs.
  4,000 games at 100,000 nodes against main. **Pass:** the coarse version loses 12 or more, so about 4 are to be had. **Dead:** the loss is certainly under 6 (its interval stays above −6), so less than 2 are to be had.
- **If it passes.** Keep the remainder per ply in the search stack, add it to the next reduction, store whole plies in the hash table. About 40 lines. Then let the next tune move the small terms, and try part-ply extensions (recapture, only reply), which failed or were never tried as whole plies.
- **Risk.** The same position is searched to slightly different depths on different paths, which costs some table cutoffs.

### 2. Reduce by side to move *and* by who is ahead

- **Source.** [Lim and Lee, Properties of Forward Pruning](https://cdn.aaai.org/AAAI/2006/AAAI06-160.pdf) (2006).
- **Shown.** In theory and in artificial trees only. A wrongly pruned move at our own nodes is filtered out when most lines win for us, because another move does as well. At the opponent's nodes it hides a refutation. The effect **reverses when we are losing**. The authors say real game trees remain to be tested.
- **What we have tried.** OpenBench 82: more reduction on our own moves against the reverse, **whatever the score**: −6.9 [−14.4, +0.6], 2,432 games. That leans against the paper's simple rule. "The other way round" waits in the list for the next tune. (Test 81, the first try, gave exactly 0.0 with no spread over 4,006 games. Both sides apparently played the same engine, so it says nothing.)
- **How this differs.** The sign follows the score of the last finished iteration: above +50 centipawns more on our own moves, below −50 more on the opponent's, nothing in between.
- **Ceiling test.** The rule against its reverse, half a ply each way, 8,000 games at 100,000 nodes. **Pass:** +8 or more, interval clear of zero. **Dead:** upper end below +8. The reverse arm winning by the same margin is also a finding: then that one goes to a gate.
- **Cost.** About 15 lines on the code of test 82. Check first that "own" there means the side to move at the root.

### 3. One scale for all margins, taken from this search's own errors

- **Source.** [KataGo's description of its methods](https://github.com/lightvector/KataGo/blob/master/docs/KataGoMethods.md), "Dynamic Variance-Scaled cPUCT" and "Uncertainty-Weighted MCTS Playouts" (author's prose; no code read).
- **Shown.** The two together: about +75 over the previous release, about +50 over it with its constant retuned. Go, Monte Carlo search, GPU; the two parts are not separated. The reasoning is general: if score differences in a position are twice as large, every constant measured in score should double.
- **Does it carry over?** The reasoning does. The size does not. Our Monte Carlo engine has the variance part and gained 18 in timed games (`VSPREAD`).
- **What we have tried.** Margins scaled *per node* by predicted error: −0.3, +0.7, +0.1 and +3.0, each ±6.5 at fixed nodes. By piece count: −2.8, closed. A forecast for one node is weak (our studies agree on that). An average over thousands of nodes of the same search is a different quantity, and I found no test of it.
- **Signal, free.** The mean gap between static score and search score at nodes of depth 4 and more, which the correction-history update already sees.
- **Test before any games.** Log it on 1,000 roots at 25,000 and 100,000 nodes. **Go on** only if the two halves of a search agree on it (correlation 0.7 or more across roots) and it varies by 25% or more between roots. Otherwise there is nothing to scale by.
- **Ceiling test.** Reverse futility, futility, razoring, ProbCut and singular margins times the relative scale, limited to 0.75 to 1.33, against the inverse scale. 8,000 games, same bar as idea 2.
- **Against it.** Our tunes found no large slope in any single margin, so moving them by up to a third may simply not matter.

### 4. Prune by how many alternatives the line still has

- **Source.** [Björnsson and Marsland, Risk Management in Game-Tree Pruning](https://web.archive.org/web/2012id_/http://webdocs.cs.ualberta.ca/~tony/RecentPapers/isj99.pdf) (2000); Lim and Lee as above on how errors travel.
- **Shown.** A pruning mistake matters only if it reaches the root. If a side had other good moves earlier on the line, one of them repairs it. The authors counted untried moves with a positive history score on the path and relaxed the null-move bound by 10 or 20 hundredths of a pawn accordingly: 55.5% of 100 games, while a fixed 20 lost with 41%. Too few games to prove anything.
- **What we have.** Pruning looks at the node alone: depth, improving, expected cut node. Nothing about the path except the singular-extension budget. Test 115 (margin by node type) was −1.1 [−6.8, +4.7]. Conspiracy numbers, a relative of this idea, failed as a forecast at the *root*; they were not tried on pruning margins.
- **Ceiling test.** Count, for each side, the earlier nodes on the line where it still has an untried quiet with good history. Relax or tighten the reverse futility and null-move bounds by that class, against the same rule with the classes swapped. Equal average margin in both arms, 8,000 games, same bar as idea 2.
- **Against it.** Our history says little about single moves at cut nodes: in the paper on multi-cut below, the count of moves with good history hardly separated true from false cut nodes. The original count needs all quiets scored, which we avoid at nodes the first move settles.

### 5, 6 and 7. Three old ideas for one counting run

One research build and one instrumented run on ordinary middlegame roots at 100,000 to 1,000,000 nodes. No games unless a bar is met. For scale: 4% fewer nodes for the same result is worth about 4.5 Elo at 76 per doubling, before its cost.

**5. Enhanced transposition cutoffs.**
- [Plaat and others, Exploiting Graph Properties](https://cdn.aaai.org/AAAI/1996/AAAI96-035.pdf) (1996): 28% fewer nodes in chess at depth 8, 22% in checkers, at fixed depth. The paper's own warning is that node counts do not settle it once search is selective.
- We tried it: `search-child-tt-cut-r1`, −0.9 [−8.6, +6.8] in 2,316 fixed-node games, stopped by its rule. Reason to look again: on Apple and AVX-512 machines main already requests the children's entries early, so part of the cost is paid.
- **Bar:** probes at depth 6 and more must save at least 3% of all nodes, net of nodes the usual first move would have saved anyway. Below that, closed for good.

**6. Cheapest likely cutoff first.**
- [Furtak and Buro](https://www.ijcai.org/Proceedings/09/Papers/089.pdf) (2009) prove that trying moves in order of *subtree size divided by chance of a cutoff* minimises expected nodes at a cut node. 35 to 39% fewer nodes in artificial trees, 39% in the card game skat. No chess result.
- We order by chance alone. Our oracle for that gives 12.8% (quiets) and 27.5% (all moves). The cost side was never measured.
- **Bar:** an oracle that knows the sizes must save at least 10 points more than the oracle that knows only which moves cut. Then ask whether anything known beforehand predicts size.

**7. Re-search in two steps.**
- Winands and Björnsson (2008): after a reduced move beats the bound, search it at a middle depth before the full one. It helped them as much as their other enhancement.
- `research-steer-*` and `feat-lmr-deeper*` changed the *final* depth and gained nothing. A middle step was not tried.
- **Expect a no.** In our November counts only 0.3 to 1.3% of reduced moves beat the bound and about half of those were confirmed. **Bar:** unconfirmed full re-searches of moves reduced by three plies or more must take at least 6% of all nodes.

### 8. Let the threads vote

- **Source.** Shogi, 2010 to 2013: a majority of different programs played better than each alone, and in the [Akara system](https://ginza.tkl.iis.u-tokyo.ac.jp/new/uploads/publication_file/file/614/06598505.pdf) voting raised the winning rate from 62% to 73% (search extracts only; the file would not download). [Ryfamate](https://www.apply.computer-shogi.org/wcsc36/appeal/appeal_final_260504.pdf) still entered with a modified majority vote in 2026.
- **Does it carry over?** Weakly: their voters were different programs, ours are copies that share a table.
- **What we have.** OpenBench 226 (deepest finished thread) is running. Voting by depth and score together is untested.
- **Test.** If the stored outputs of `team-cores-1228` hold each thread's move, score and depth, replay vote rules on the 7,961 positions of the second set. **Bar:** −0.04 hundredths of a point a move, the bar of that study. Otherwise wait for 226. No effect on the one-CPU list.

## Everything read

"Full" is all or nearly all of the text, "part" the sections on method and results, "end" the conclusions with a look at the results, "abstract" only that. Sources without a link here are linked above.

### Alpha-beta and selectivity

| Source | Read | What it gives us | Verdict |
|---|---|---|---|
| Schaeffer 1989, history heuristic in practice ([copy](https://web.archive.org/web/2014id_/http://webdocs.cs.ualberta.ca/~jonathan/publications/ai_publications/pami.pdf)) | part | Hash table plus history give 99% of the possible node savings to depth 8. Not storing history from the last ply helped a little | Have it. The last point runs against our data: *larger* shallow bonuses gained +5.9 in November |
| Plaat and others 1996, [Best-First Fixed-Depth Minimax](https://liacs.leidenuniv.nl/~plaata1/papers/aij-final1.pdf); [1995 version](https://arxiv.org/pdf/1702.03401) | end | SSS* is alpha-beta with a table and null windows; MTD(f) saves a few percent | **Not worth it.** The authors say the choice of algorithm hardly matters once the enhancements are in. MTD(f) has no open window, so our special care for principal-variation nodes would go. Take it off the "one afternoon" list |
| Plaat and others 1996, graph properties | part | Child-table cutoffs, order by branching | Idea 5 |
| Furtak and Buro 2009 | full | Order by cost over chance | Idea 6 |
| Björnsson and Marsland 2001, [Multi-Cut](https://web.archive.org/web/2012id_/http://webdocs.cs.ualberta.ca/~tony/RecentPapers/tcs99.pdf) | part | 20% fewer nodes. False cut nodes had 0.3 promising replies by quiescence, true ones 20 | Have the singular form. A separate form pays for extra searches at nodes that null move and ProbCut already cover: no |
| Björnsson and Marsland 2000, risk management | full | Path alternatives | Idea 4 |
| David-Tabibi and Netanyahu 2002, [Verified Null-Move Pruning](https://arxiv.org/abs/0808.1125) | part | Reduce instead of cutting; finds zugzwang | **Not worth it.** Our check found 0.2 to 0.3% of cutoffs overturned from depth 10 |
| David-Tabibi and Netanyahu 2008, extended null-move reductions | abstract | Reduce after a fail high | Same reason |
| Heinz 1998 to 2000, [futility](https://people.csail.mit.edu/heinz/dt/node25.html), adaptive null move, AEL | abstracts, short pages | 10 to 50% fewer nodes with tactics kept | Have all three |
| Jiang and Buro 2003, [ProbCut in chess](https://www.cs.ubc.ca/~jiang/papers/mpc_main.pdf) | full | Single ProbCut level, several depth pairs better | **Closed here**: +1.8, −4.0, −8.8. Today's ProbCut is worth 8 in all |
| Lim and Lee 2006, [RankCut](https://www.comp.nus.edu.sg/~leews/publications/AAAI06-161.pdf) | full | Reduce the rest once a better move has become unlikely, given what happened so far at this node | **Closed in effect.** `flow-1224` tried what the node has seen (+1.9, +2.4, +0.7, each ±5.8), and a far better model lost as `budget-search-1226` |
| Lim and Lee 2006, properties | part | Side to move, depth of errors | Idea 2 |
| Smith and Nau 1994, [Analysis of Forward Pruning](https://www.cs.umd.edu/~nau/papers/smith1994analysis.pdf) | end | Pruning pays when sibling values are alike and exceptions can be spotted | Explains why perfect knowledge of missed quiets is worth +94 and none of our forecasts |
| Anantharaman, Campbell, Hsu 1990, singular extensions | second hand | About +30 for Deep Thought | Have it; the double extension is merged |
| Beal 1999, [thesis, null-move quiescence](https://project.dke.maastrichtuniversity.nl/games/files/phd/Beal_thesis.pdf) | part of ch. 10 | Standing pat *is* a null move; quiescence can be stacked in levels | Have the first level. A second level is a search of the threat, which `redo-qs-checks` (−0.9) and the leaf studies give no reason to expect gains from |
| Hoki and Muramatsu 2012, three pruning methods in shogi | reference only | – | Not found; no verdict |
| Winands and others 2004, [relative history](https://dke.maastrichtuniversity.nl/m.winands/documents/relhis.pdf) | end | 10 to 15% fewer nodes | Have the aim through maluses and bounded updates |
| Breuker 1998, [thesis, transposition tables](https://project.dke.maastrichtuniversity.nl/games/files/phd/Breuker_thesis.pdf) | part of ch. 2 (scanned) | Keep the entry with the most nodes, not the deepest. The schemes differ by 3% once the table is large | **Not worth it** at 256 MB, where we lose 0.1% of entries too early |
| Kishimoto and Müller 2004, [graph history interaction](https://web.archive.org/web/2012id_/http://webdocs.cs.ualberta.ca/~mmueller/ps/aaai-ghi.pdf) | part | A correct cure for proofs, at small cost | **Not worth Elo.** Our repetition fixes at 60+0.6: +3.3 [−0.2, +6.7] and −2.6 [−7.4, +2.2] |

### Learning inside search

| Source | Read | What it gives us | Verdict |
|---|---|---|---|
| Tsuruoka 2002; Winands and Björnsson 2008 | full | Depth from move probability | Ideas 1 and 7. The full form lost 48 here |
| Sato and Takahashi 2009, [probabilities from search results](https://www.hpcs.cs.tsukuba.ac.jp/~ysato/gpw09r.pdf) (Japanese) | most | Learned by remaining depth, with killers and history as inputs: about 60% against the version from human games | Same family: closed |
| Björnsson and Marsland 2001 and [2002](https://web.archive.org/web/2012id_/http://webdocs.cs.ualberta.ca/~tony/RecentPapers/jcis01.pdf) | full; end | Tune by nodes needed to reach the refutation. Weights from a tactical suite came out unlike those from games | Idea 1. A warning against tuning on tactical suites |
| Kocsis 2003, [Learning Search Decisions](https://project.dke.maastrichtuniversity.nl/games/files/phd/Kocsis_thesis.pdf) | parts (scanned) | Neural move ordering, learned pruning, learned time use, at depths to 11 | Ordering net and learned clock are both closed here |
| Moriarty and Miikkulainen 1994, [Focus Networks](https://cdn.aaai.org/AAAI/1994/AAAI94-211.pdf) | most | Evolved networks choose which moves minimax sees: matches a strong Othello program with fewer nodes, at two plies | No: same as our learned pruning, which played worse than its offline accuracy |
| David-Tabibi and others 2010, [genetic tuning](https://arxiv.org/abs/1009.0550) | part | Random start to the level of eight years of hand tuning, by solving test positions | Our tunes by games are better aimed |
| Veness and others 2009, [TreeStrap](https://papers.nips.cc/paper/2009/file/389bc7bb1e1c2a5e7e147703232a88f6-Paper.pdf) | part | Train on every node of the tree | For the net review; learning during a game lost 10 here |
| KataGo methods: subtree value bias correction | full section | Learn the net's error by local pattern during the search: +30 to +60 | **Have it.** This is correction history (38 at 100,000 nodes). Finer keys: last two moves +0.9 [−2.8, +4.7], threatened pieces −4.0 [−11.9, +3.9] |
| KataGo methods: short-term targets, optimistic policy | full sections | +40 to +90 for the policy | For the Monte Carlo engine, whose notes already list them |
| Wu and others 2023, [online fine-tuning](https://arxiv.org/abs/2311.07178) | part | Retrain during the solving of one Go position | No: our in-game learning −10.4 [−17.2, −3.7] |
| Guez and others 2018, [MCTSnets](https://arxiv.org/abs/1802.04697) | abstract | A search learned end to end, small puzzles | No for alpha-beta |
| Carlson 2026, [Matilda](https://arxiv.org/abs/2606.25176) | abstract, part on allocation | Learned choice of how long to search, for *predicting human moves*: better than random mixing with Stockfish, far from the ceiling; no better with Lc0 | Agrees with our closed stopping studies |
| Godescu 2011, [information theory of chess search](https://arxiv.org/abs/1112.2144) | end | A theory of fractional plies | Nothing testable beyond idea 1 |

### Best-first search, pathology, metareasoning

| Source | Read | What it gives us | Verdict |
|---|---|---|---|
| Cohen-Solal 2025, [22-game comparison](https://arxiv.org/abs/2505.09639) | part, all tables | Unbounded best-first wins 17 of 22 games at 10 s a move. **In chess k-best alpha-beta scores +14 ±3 against its +3 ±2** (plain alpha-beta −36) | **Not worth it.** Neural evaluations at 10 s a move, and the plain alpha-beta is far weaker than ours |
| Cohen-Solal and Cazenave 2025, [four changes to it](https://arxiv.org/abs/2505.04525) | full | Tables and proven results help by 2 to 5 points | Same |
| Cohen-Solal [2020](https://arxiv.org/abs/2008.01188), [2023](https://arxiv.org/abs/2012.10700), [2026](https://arxiv.org/abs/2603.24572) | end | Learn from every value in the tree; proof of completeness | For the net review |
| Korf and Chickering 1994, [best-first minimax](https://cdn.aaai.org/AAAI/1994/AAAI94-210.pdf) | end | Beats alpha-beta in Othello while shallow, **loses deeper**; a mix of both was best | Closed here: +0.093 [+0.017, +0.169] hundredths of a point *worse* a move |
| Rivest 1987, [min/max approximation](https://people.csail.mit.edu/rivest/pubs/Riv87c.pdf) | results | Better at equal moves, worse at equal time (186 to 239) | Same lesson |
| Russell 1989, [value of computation](https://arxiv.org/abs/1304.1133); Baum and Smith 1993, [Bayesian search](https://cdn.aaai.org/Symposia/Fall/1993/FS-93-02/FS93-02-007.pdf) | end | Search where the decision may change | Closed 29 December in both small and large trees |
| Hay, Russell and others 2012, [Selecting Computations](https://arxiv.org/abs/1207.5879) | part | Value-of-information stopping: up to 64% against plain UCT in Go | Our stopping rule: −5.2 [−15.1, +4.0] |
| McAllester and Yuret 1993, alpha-beta conspiracy search | abstract | A depth for each side | Later authors report unfavourable results; conspiracy signals closed here |
| Kishimoto and others 2012, [twenty years of proof numbers](https://web.archive.org/web/2012id_/http://webdocs.cs.ualberta.ca/~mmueller/ps/ICGA2012PNS.pdf); [Gao 2021](https://arxiv.org/abs/2103.16692) | end | The way to solve games and find long mates | **Not worth Elo**: about 0.2 at most by our paper estimate. A mate-finding feature, if ever |
| Randall and others 2024, [Expected Work Search](https://arxiv.org/abs/2405.05594); Kowalski and others 2025, [proof-number MCTS](https://arxiv.org/abs/2506.13249) | abstract | Same family, for solving and for MCTS | No |
| Baier and Winands [2018](https://jair.org/index.php/jair/article/view/11208); Lanctot and others 2014, [implicit minimax](https://arxiv.org/abs/1406.0486) | end | Small minimax searches inside MCTS help | For the Monte Carlo engine only |
| Danihelka and others 2022, Gumbel; Czech and others 2020, [graph search](https://arxiv.org/abs/2012.11045) | end; abstract | Few-visit and shared-node MCTS | Same |
| Nau and others 2010, [When is it better not to look ahead?](https://www.cs.umd.edu/~nau/papers/nau2010when.pdf) | end | Deeper search hurts in coarse, unlike-sibling, wide trees; 6.9 to 8.5% of chess positions "very likely" locally | Fine-grained scores and similar siblings are why depth helps us. No rule follows |
| Nguyen and Ramanujan 2024, [pathology in MCTS](https://arxiv.org/abs/2212.05208) | part | UCT can get worse with more search where single moves decide | A reason MCTS struggles in sharp chess |
| Guid and Bratko 2007, [diminishing returns](https://web.archive.org/web/2012id_/http://www.ailab.si/matej/doc/Factors_Affecting_Diminishing_Returns.pdf) | half | 40,000 positions: the best move changes less in decided positions and with a better evaluation | Better nets shrink what extra depth buys. As a clock signal it is weak; learned stopping is closed |

### Threads and time

| Source | Read | What it gives us | Verdict |
|---|---|---|---|
| Weill 1996, ABDADA | abstract | Put off moves another thread is on | Tried 28 December: +0.069 [+0.006, +0.132] hundredths of a point worse a move |
| [Forum measurements](https://talkchess.com/viewtopic.php?p=631851) of Lazy SMP, ABDADA, split-point search | extracts | They disagree; time to depth favours splitting, games often do not | No new form to try |
| Akara, Obata and others 2010 to 2013 | extracts | Voting | Idea 8 |
| Huang, Coulom, Lin 2010, [time in Go](https://www.remi-coulom.fr/Publications/TimeManagement.pdf) | end | Allocation matters a lot in Go | Late tilt: +0.1 [−3.3, +3.4] at 60+0.6, closed |
| Baier and Winands 2015, [time for MCTS](https://dke.maastrichtuniversity.nl/m.winands/documents/time_management_for_monte_carlo_tree_search.pdf) | part | Best rule: stop once the runner-up cannot catch up; 55 to 65% | Have the counterpart (node share). A sharper stop lost: −4.1 [−11.8, +3.6] |
| Lan and others 2020, [Learning to Stop](https://arxiv.org/abs/2012.07910) | part | 2.5 times fewer simulations at 46.5% | Our stopping signals explain almost nothing (R² 0.005) |
| Rheude 2021, [clock net](https://ml-research.github.io/papers/rheude2021time.pdf); Burduli and Wu, [chess clock models](https://cis.temple.edu/~wu/research/publications/Publication_files/Paper_Guga.pdf) | end | Learned from human games; the first shows no advantage in play | No |

### Newer work outside chess

| Source | Read | What it gives us |
|---|---|---|
| World Computer Shogi Championship team papers, [2024](https://www.apply.computer-shogi.org/wcsc34/appeal/appeal_final_240504.pdf), [2025](https://www.apply.computer-shogi.org/wcsc35/appeal/appeal_round2_250503.pdf), [2026](https://www.apply.computer-shogi.org/wcsc36/appeal/appeal_final_260504.pdf) | most, authors' prose | What they describe is nets, distillation and opening books. The one pure alpha-beta team I saw in the 2026 file describes its search as an existing library plus its own changes, ideas from Stockfish and SPSA |
| Takizawa 2023, [Othello is solved](https://arxiv.org/abs/2310.19387) | end | Plain alpha-beta with a good evaluation, split over many machines. Cost was driven by errors of the evaluation in odd positions |
| Trudeau and Bowling 2023, [Go-Exploit](https://arxiv.org/abs/2302.12359) | part | Start self-play from positions *inside* searches: for the data review |
| 2026, [Efficient Self-Play Chess](https://arxiv.org/abs/2609.37447) | end | Learned allocation and early stopping gave little there too |

## What not to try, in one list

MTD(f) · verified or extended null move · multi-ProbCut · a separate multi-cut · RankCut and other "will a better move come?" models · policy nets for ordering · any per-node forecast of the evaluation's error · best-first or conspiracy trees ·
proof-number search for Elo · learned stopping or a learned clock · replacement by subtree size · learning during the game. Each has a number above or in `tried.py`.
Reopen only for a signal we do not have today, and go straight to games: our offline accuracy has not predicted play.

## Limits

- **Not reached:** Björnsson's thesis (the library refuses automated access), Greer 2013, a 2025 Swedish comparison of parallel searches, Junghanns's 1998 survey of alternatives to alpha-beta, B* and Palay's work, dynamic tree splitting, and the originals behind "abstract" and "second hand" above.
  For Björnsson I used his papers; nothing above rests on the others.
- My search for 2018 to 2026 work was several queries plus the references met on the way. "I found none" is not "there is none". Papers in Japanese were read only where linked.
- Two theses are scans read by character recognition; figures from them are approximate.
- November counts (idea 7) are from an older engine and net.
- Neighbouring results come from `tried.py`, `plan.md` and the study write-ups. I did not recheck them.
- No engine source was opened, nor our 19 November peer analysis. Some papers print pseudo-code and settings; none of their settings is proposed here.
