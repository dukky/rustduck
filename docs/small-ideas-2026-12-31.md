# Small ideas: what we dropped for being small, and what 2025 and 2026 brought (31 December 2026)

Reading, and small sums on stored results. No builds, games, training or servers. **E** = measured, here or in the source; **G** = my guess. Intervals are 95%, Elo is self-play.
Sums: [`research/small-ideas-1231/bundle.py`](../research/small-ideas-1231/bundle.py), output beside it.

## (a) The answer

1. **Were we too optimistic and dropping small ideas? Dropping them, yes.** The bar asked each idea to win a match alone, and those matches could not see 1 or 2 Elo. I count 35 small search ideas tested singly since 18 December: 15 read above zero, and only one of them was merged on its own.
2. **But do not expect a hidden treasure.** Without three clear losers the 32 others average +0.1, and their true spread is somewhere between 0 and 1.5 Elo. So a typical idea is worth nothing, and a few are probably worth 1 to 3.
3. **The cure is to play them together.** With 14 rules on and off at random inside one tune, every rule is judged by all 50,000 games. Expected in total: **about +4, anywhere from 0 to +9** (G).
4. **How to do it matters.** An ordinary tune, as this evening's, with its usual small steps sees a rule worth +2 at only 1.4 standard errors; the same games with the rule fully on or fully off see it at 2.6. Switching everything on without a test would bring about +1.
5. **This evening's +8.9 does not show that the three ideas gained.** With the forecast it reads about +5 ± 3. The tune gave evidence for the stale-entry reduction only; the other two moved by less than chance.
6. **Particle physics, Gomoku and shogi did land something.** The physics form (a small layer for each particle) is an arm of the piece-state training planned for tonight. Rapfi's Gomoku net says smaller is better on the clock, and our 768-column net tests that.
   Shogi gives one new number: **removing repeated positions from the training data +18.8 [+7, +30]**. Counted since (section g): 22.5% of ours are repeats, nearly all in openings and in endings of six men or fewer.
7. **What landed in 2025 and 2026 and matters for a CPU engine is mostly in the top engines already, and with us:** attack inputs, pairs of pawns, training for rounding, correction history, Leela-scored data. Of the public list we lack two net items: 32 output heads and thinned repeats.
8. **The famous machine-learning advances mostly do not apply:** they need large dense nets, graphics cards or scarce data. Muon, the most copied, loses its lead when the old method is tuned well.
9. **How the top engines got ahead agrees with your point.** Stockfish gained 46 and 44 Elo in two releases; Triumviratus reports 21 and 14 in two months, naming many small changes and no single cause. They also clean up: Triumviratus threw out about 300 dead settings.
10. **Do next:** port the 14 rules (table b), and start the bundle after the net is settled.

## Part 1. The harvest

**Closed by evidence, stays closed** (interval against it, or no reach): pawn-structure history (-14.5, -9.8), checks ordered earlier (-30), late quiets skipped by the child's table entry (-11.7), table entries judged by age (-6.6), correction by threatened pieces (-4.0), capture history in quiescence (-3.7), capture reductions (four forms, -3.6 [-6.2, -0.9]),
reduction by a continuous history term and the shallower singular check (taken out on 23 December, +3.9 for removing them), deeper re-search (-7.6, -3.5), adaptive reductions, eval-uncertainty margins (four forms near 0), tighter margins on a full board alone, lazy evaluation, learned clock and stopping, triple extension, blanket extra reductions, material scaling of the value.
Reach too small to matter: reverse futility at nodes once on the main line (0.04% of prunes), killers from two plies earlier, hints from siblings, the piece a null move shows to be in danger (0.3% of nodes).

**Closed only for being small, or never played:**

| Idea | Seen | Where it is now |
|---|---|---|
| Follow-up history in the quiet order | +4.8 ±6.5 fixed nodes, +1.2 ±4.0 timed | table b |
| History by change of our evaluation | +5.2 ±5.6, +0.8 ±6.4 | table b |
| Late move pruning at depth 4 and more | +1.8 [0.3, 3.4], -0.9 ±4.0 long | table b |
| Its limit by "improving"; more reduction after a capturing table move | +2.0 ±4.7; +3.3 ±3.8 and -3.9 ±5.9 | table b; **rebuilt, reviewed, never played** (`retune-1222`, 0 games) |
| Late evasions reduced | +4.5 [0.4, 8.6] short, -0.6 ±4.3 long | table b |
| Less reduction after a slow refutation; credit for table cutoffs; more reduction after instant refutations | +2.4, +1.9, +0.7, each ±5.8 | first two in table b |
| Null-move depth by the lead over beta | +1.1 ±2.5 (20,160 games) | table b |
| Reverse futility follows the last move's history | +1.0 ±3.9 | table b |
| Correction by the last two moves | +0.9 ±3.8 | table b |
| Child's value corrected in the near-alpha term | -1.9 ±6.4 on an old net | table b: it repairs an inconsistency |
| Quiets ranked by the plain sum, larger history step | 4% fewer nodes, no games | table b and numbers |
| Reductions by who is ahead, the other way round | test 228 running: -12.0 [-24.0, -0.1] for the first way | table b, once 228 has ended below zero |
| Passer pushes kept; two plies on the main line; correction learns from more bounds | +1.1 ±5.3; 1.3% of singular tests; +0.2 ±4.6 | reserve |
| Never tuned: `ReverseFutilityMarginD1`, razoring, `NmpEvalMargin`, two move-count limits, correction weights | – | numbers beside table b |
| Net: 32 output heads, duplicates, error exponent, `--rel-lean`, results smoothed by a second net | +2, +0.5, +0.5, 2.5 Elo of time, +1.5 (all G) | table c |
| Monte Carlo: fading prior, weight of unsure leaves, mix by phase | +3, 0 to 20, "later" (G) | table d |

The November verdicts on histories came from tables that stood near zero; the figures above are the December retests.

## Part 2. What landed in 2025 and 2026

"Landed" = used by winners or measured by someone other than its inventor.

| Field | What landed | In top chess engines? | For us |
|---|---|---|---|
| Chess nets | Attack inputs ([Stockfish 18](https://stockfishchess.org/blog/2026/stockfish-18/), PlentyChess, Reckless); pairs of pawns ([Stockfish 19](https://stockfishchess.org/blog/2026/stockfish-19/), Viridithas 20, Triumviratus) | yes | have the first; the second is training now. Stockfish's pairs [failed short, passed long](https://nextchessmove.com/dev-builds/sf14/f4bcd40409f94bd397a083c5d6243bac6dcc6d85) and took about 425,000 games: **judge ours at 60+0.6** |
| | Training that knows the rounding (Stockfish 19) | yes | have it since December |
| | Blocks by enemy queen, more output heads ([Stockfish, October](https://nextchessmove.com/dev-builds/sf14/5c4cef0bfe61fb3249178b2bcf21f5673557efe7)) | newest only | have the blocks; heads: table c |
| | The small second net for lopsided positions was *retired* | yes | never had one; confirms our closed lazy evaluation |
| Chess search | Correction history. Beyond it the notes name no new mechanism: retuning, rebalanced histories, removed settings ([Triumviratus](https://github.com/Tors3/Triumviratus/releases), [Viridithas](https://github.com/cosmobobak/viridithas/releases)) | yes | supports bundles over inventions |
| Shogi ([2026 finalists](https://www.apply.computer-shogi.org/wcsc36/appeal/appeal_final_260504.pdf), authors' prose, read in Japanese) | Team 奏乗: repeats removed, 24.0 to 14.5 billion positions: +18.8 [+7, +30], 3,264 games. Twice the data (8 to 16 billion): -49.7 to -20.9 against one engine, 1,000 games each. Columns 512, 1,024, 1,536: level. One of four large teachers was clearly best | partly (Leela scores) | **count repeats**; width agrees with our own study |
| | Hisui (winner): alpha-beta with a distilled net, tuned by SPSA, search ideas from Stockfish; no change since autumn | same recipe | nothing new |
| | AobaZero: self-play from drawn positions of old games instead of the start +20; joining move orders +29 | games from books are usual | for our next own games, not a tune |
| Gomoku ([Gomocup 2026](https://gomocup.org/results/gomocup-result-2026/), [2025](https://gomocup.org/results/gomocup-result-2025)) | Rapfi won again; its 2025 net was made *smaller*. Second by 9 Elo: a KataGo relative | size: yes | 768 columns |
| Go ([KataGo releases](https://github.com/lightvector/KataGo/releases)) | Transformers replaced convolutions; Muon "a lot faster"; no Elo given | Leela only | needs a graphics card |
| Physics triggers | A small layer for each particle instead of pairs ([JEDI-linear](https://arxiv.org/abs/2508.15468)) | not found | arm `small` of the piece states |
| Optimisers | Muon: ahead on [small dense nets](https://arxiv.org/abs/2604.15297) by 0.3%, where plain weight averaging gave 0.7%; no consistent lead in [matrix factorisation](https://proceedings.mlr.press/v334/parviz26a.html) (search summary), nearer to our shape | no | our averages gained nothing. No |
| Sparse tables | A budget on row norms stops the loss from repeated passes ([Li and Lyu, ICLR 2026](https://arxiv.org/abs/2511.06374), in production) | not found | our rows see each position 5.8 times. Only if the duplicate count or the memorising check of 30 December says that repeats hurt |
| Planning, logic | Language models rewrote solver rules; one such solver [won the 2025 SAT competition](https://www.ijcai.org/proceedings/2026/257) (authors' claim) | not found | needs a cheap exact score; ours is thousands of games. The bundle is our cheap form |
| Tree search with nets | A careful [self-play study](https://arxiv.org/abs/2609.37447): graph search, fast/full searches, learned allocation and early stopping all gave nothing | – | agrees with our closed list |
| Systems | Faster kernels for 1 to 4 bit language models | no | our cost is waiting for rows, not arithmetic |
| Testing | Many on/off factors in one experiment, weak ones dropped, the rest replayed ([2026](https://arxiv.org/abs/2604.08804)); most pairs of changes [interact little](https://arxiv.org/html/2604.16671) (their summary of others) | not found in chess notes | section f |

**Needs a scale we do not have:** transformers, Leela-size teachers (and those labels need the owner's yes), hundreds of billions of positions. **Applies here:** repeats, output heads, bundles, and the per-piece layer.

## (b) The next tune for Rustduck

Every rule is off by default. *Ends* are the two values that are played; the range is for a later tune of the size. "Elo" is what I expect from the rule if switched on blindly: the pooled tests above, pulled towards -0.3 because most ideas are worth nothing. A rule that survives is worth about +1.5.
Work: P = code exists on the named branch and must be ported (most conflict with main), about an hour each with tests; N = new.

| # | Switch | Rule | Where | Ends; range | Why it might help | Work | Elo |
|---|---|---|---|---|---|---|---|
| 1 | `LmpDeepStep` | past depth 3, stop quiets after the depth-3 limit plus this many a ply, to depth 8 | move loop | 5, off; 3 to 31 | our tree is wide just there | P `retune-1222` | +0.8 |
| 2 | `LmrEvasion` | late quiet evasions after three searched moves are reduced one ply | reductions, in check | 0, 1; 0 to 3 | in check nothing is reduced today | P `idea-evasion-lmr-1222-r2` | +0.4 |
| 3 | `FollowupOrderPct` | add the history of (our move before, this move) to the order of quiets | quiet scoring | 0, 100; 0 to 200 | cut rate +0.4 to 0.6 points in today's study | P `search-followup-hist` | +0.3 |
| 4 | `EvalHistMul16` | a quiet's history rises with the evaluation it brought | after the child's evaluation | 0, 32; 0 to 64 | learns from every move, not only from cutoffs | P `search-evaldiff-hist` | +0.3 |
| 5 | `NmpGapDiv` | null move goes a ply deeper in reduction for every 200 points over beta, at most 3 | null move | off, 200; 100 to 400 | far ahead needs less proof | P `nmp-gap-200` | +0.2 |
| 6 | `LmrTtCapture1024` | quiets are reduced more when the table move is a capture, less when not | reductions | 0, 1024; -512 to 1536 | a tactical node rarely turns on a quiet | P `retune-1222` | +0.1 |
| 7 | `LmpImprovingPct` | move-count limits lower when not improving, higher when improving | move loop | 0, 16; -25 to 60 | `improving` pays everywhere else | P `retune-1222` | 0 |
| 8 | `LmrSlowRefute1024` | after a move of this node needed a second reply to be refuted, later quiets are reduced less | reductions | 0, 512; 0 to 1024 | the node has shown to be hard | P `flow-1224` | 0 |
| 9 | `TtCutCreditPct` | a quiet table move that cuts from the table gets this share of the history bonus | table cutoff | 0, 50; 0 to 100 | most cutoffs teach nothing today | P `flow-1224` | -0.1 |
| 10 | `CorrWeightPair` | correct the value by the last two moves together | static value | 0, 64; 0 to 128 | explained 3.6 points more of the squared error offline | P `idea-corr-pair-1222` | 0 |
| 11 | `RfpHistMul` | the reverse futility margin follows the history of the move that led here | reverse futility | 0, 75; 0 to 150 | wrong cuts 4.1 times as frequent after good moves | P `cpw-rfp-history-1222-r2` | 0 |
| 12 | `LmrChildCorrected` | the near-alpha test uses the child's corrected value | reductions | 0, 1 | alpha is a corrected number, the child's is raw | P `fault-b-near-alpha-eval` (merges cleanly) | -0.4 |
| 13 | `QuietSumOrder` | quiets without a good history are ranked by the plain sum of the tables; **the reduction keeps today's test** | quiet scoring, vector code too | 0, 1 | a bad reply history is ignored today | N, 40 lines | -0.3 |
| 14 | `RfpOppWorse` | smaller reverse futility margin when the opponent's last move lowered his own evaluation | reverse futility | 0, 25%; 0 to 50% | his plan has just failed | N, 10 lines | -0.3 |
| 15 | `LmrAhead1024` | when ahead, reduce our own late quiets less and the opponent's more; behind, the reverse | reductions | 0, -512; -768 to 0 | the way that test 228 favours so far | P `search-asym-1230` (clean) | wait for 228 |
| 16 | `LowPlyHistory` | a small extra history for the first four plies of the tree, cleared at each move | quiet scoring near the root | 0, 1 | the root's quiets are ranked by leaf experience | N, 50 lines | -0.3, reserve |
| 17, 18 | `LmrPvNode1024`, `CaptureHistoryWinMul` | **re-check of two rules merged this evening** | – | 480, 0; 54, 0 | z -0.3 and -0.9: nothing speaks for them | none | 0 |

**First bundle: 1 to 14, with 17 and 18 as re-checks.** `tried.py` was asked for each; the overlaps are the tests in part 1. Nothing was found for 13, 14 and 16 (nearest to 14: hindsight depth, -2.3 ±5.6).

**Must not be combined**
- **Order of quiets: 3, 4, 9, 13 and a larger history step are one family.** A perfect order of quiets is worth about 15 Elo, so they share a small pot. Keep at most two after the screen, and leave the step itself out of the numbers in this run.
- 1 and 7 both set move counts: fix `LmpLimitD3` meanwhile. 5 with `NmpBase1024`: fix it, or 5 is only "more reduction". 11 and 14 both move one margin: keep at most one.
- 4 stored an extra table in `search-evaldiff-hist` together with 3: an off switch must also skip reading and writing, or the cost in time is hidden from both sides.
- Not with a new net in the same match. And never in a self-play tune: "keep men on against weaker opponents" (+2 on the list by the review), because self-play cannot see it.

**Numbers in the same games** (ordinary tuning, at most 12): `ReverseFutilityMarginD1` (43), `RazorMarginD1` and `D2` (117, 226), `NmpEvalMargin` (7), one common factor on the four correction weights, `CorrBonusDepthDiv` (5), `AspirationWidenMul` (2: the window it multiplies has just gone from 20 to 16),
and the five that moved clearly this time: `AspirationWindow`, `LmrPriority1024`, `LmrChildEval1024`, `LmrTableBase`, `StaleIirGap`.
**After a net change, first one number for all: the scale of the net's value** (100%, 85 to 130). Every margin is measured in it, today's blended net reads 3 to 6% smaller, and Viridithas credits "evaluation scaling" for its January release. Three branches for it were built on 6 December; I found no result.

## (c) The next net

An arm at 1/10 scale with 8,000 games has an error of 3.1 Elo with its seed. It cannot tell +2 from 0. So small changes go in together, and only the total is judged.

| Item | What | Time a node | Elo (G) | Together? |
|---|---|---|---|---|
| 1. **Repeats removed** | **counted, both bars passed** (14.6% of positions in boards seen more than 10 times, bar 5%; 22.5% repeats, bar 15%): each board kept with chance 2/count, section g | 0 | +1 [0, +4] | bundle A |
| 2. **32 output heads** | by men and by enemy queen, in place of 8 | about 0, not measured | +2 [-1, +5] | bundle A |
| 3. Error exponent | one value a little over 2, scale matched | 0 | +0.5 | bundle A |
| 4. Blended labels | as in the full net of today | 0 | +3.8 [-0.4, +8.0] measured | in the control *and* the arm |
| 5. Fewer relation rows (`--rel-lean`) | leaves out 23% of the changes | -2.6% | about +1 net | bundle B |
| 6. 768 columns | | -6% | +2 to +5 | own arm (planned); 5 can join it: both save time |
| 7. Pairs of pawns, one blocker | | +8 to 9%, +19% simple code | own bars | **never in a bundle**: large, costly, each needs its own answer |
| 8. Muon, row budgets, 32-wide first layer | | | under +0.5 or negative | leave out |

- **Bundle A = 1 + 2 + 3** against a control of the same data size in *samples*. None costs time, so the bar may be low: **take all at 0 or better over 8,000 games at 100,000 nodes**. That passes a true +3 in 83% and a true 0, which harms nobody, in half the cases.
- **Look at the loss of two extra nets only if something is odd.** Loss judges heads fairly (a matter of shape) and duplicates badly (a matter of data).
- If A must be split later: heads and exponent can be switched off by retraining the last stage; the data cannot. So build the data step first.
- From shogi's AobaZero, for the *next own games*: start a share of them from positions out of our old games instead of random moves. +20 there for a net that learns only from itself; I would expect under +2 for us and would not test it alone.

## (d) The Monte Carlo engine's next tune

After the new policy net, with the method of question 63 (20,000 games, fitted surface). That tune paid +30 because the settings had never been set together; expect +5 to +10 now (G).

| # | Setting | Rule | Start; range | Why | Work | Elo (G) |
|---|---|---|---|---|---|---|
| 1 | `PTGROW`, new | the policy is flattened more as a node's visits grow | 0; 0 to 0.3 | a missed reply with a tiny prior; the tune moved this way twice | 40 lines | +3 |
| 2 | `RECAPBONUS`, new | bonus on the prior of retaking on the square just taken | 0; -0.5 to 1.5 | the policy does not know the last move. The same trick for checks brought +38 | 20 lines | +3 |
| 3 | `CHECKBONUS` by depth | smaller bonus far from the root | same everywhere; 0.5 to 1.5 of it | one value serves root and leaves | 5 lines | +1 |
| 4 | `VMIX` by men on the board | weight of the second value net: base plus slope | slope 0; ±0.2 | parked in December as "later" | 5 lines | +1.5 |
| 5 | `LEAFWEIGHT`, new | a leaf counts less when the capture search moved its value a lot | 0; 0 to 0.5 | such values are the unsure ones | a day: fractional visits | +2 |
| 6 | `FPU` at the root | its own value for unseen moves at the root | as the tree; 0 to 0.6 | never separated | 5 lines | +0.5 |
| 7 | retune the seven of question 64 | – | today's values | a new policy net changes temperature and exploration | none | +3 |

- **Not together:** 1 with a free `CGROW` *and* a free `CPUCT` is three names for one direction: fix `CPUCT`. 2 and a policy net that is given the last move.
- Settings depend on the number of nodes: tune at the clock, and read question 77 first (do more simulations still pay near a million?).
- Closed, not to be revived: `MCTS_BEST`, `LCB`, penalty for losing moves, fifty-move fading (each level or worse), early stopping (-25), fading visits, learning inside the tree.
- I read no other Monte Carlo chess engine's notes for this table.

## (e) What remains as single big candidates

1. **Piece states, above all the arm `small`** (tonight's plan). The only item that lets the net say something new. Leap 3%, useful 8% by its own review.
2. **Pairs of pawns** (training) and **sliders through one blocker** (+9.2 [+3.4, +15.0] at equal nodes; its speed decides).
3. **The policy net** of the Monte Carlo engine.
4. **One net taught by the mean of several with different starts**: a free match first, then one arm.
5. **Forcing replies we miss** (32% of the lost score in 66 hand-read mistakes): only within a fixed node budget.
6. **Keep men on against weaker opponents**: small, but the only idea aimed at the list and not at ourselves; it needs its own match against other engines.

## (f) Testing a bundle honestly

**How many switches does a 50,000-game tune bear?**

| Rules, on/off in all games | Expected total if ideas spread by 1.0 / 1.5 Elo | Kept | of these truly below 0 | Chance that the total is below 0 |
|---|---|---|---|---|
| 3 | +0.5 / +1.1 | 1 | 0.1 | 10 / 6% |
| 6 | +1.1 / +2.2 | 2 | 0.2 to 0.3 | 13 / 6% |
| 12 | +2.1 / +4.6 | 3 to 4 | 0.5 | 14 / 3% |
| 20 | +3.6 / +7.6 | 5 to 6 | 0.6 to 0.9 | 11 / 2% |
| 12 rules, tested one by one with the same 50,000 games | – / +2.0 | | | |

(Average idea -0.3, kept above +0.5, pairs of rules interacting by 0.5 either way.) **With a spread near zero, which our data allow, all of this shrinks towards nothing.**

- **Noise does not eat the gain with the number.** Each rule is judged by every game: ±1.5 Elo whether there are 3 or 20. What limits the number is the supply of ideas that deserve it, rules that share one effect, and the work of review. **I would take 14 to 16.**
- For *numbers* the older figure stands: a step costs about 0.75 Elo, some 0.2 Elo is there to be won for each, and each adds about 0.02 of random walk. Twelve numbers beside the rules cost nothing noticeable.

**The procedure**
1. One build with all rules, reviewed; off means bench-identical. `retune-1222` has the OpenBench recipe: a tiny gain setting, so that a switch stays in the middle and each pair of games plays its two ends. The numbers are tuned as usual in the same games. **The recipe was reviewed but never run: 500 games first with one planted bad rule.**
2. 50,000 games at 20+0.2: about 17 hours of our servers at 3,000 an hour.
3. **Keep a rule at +0.5 or more** (its own estimate). In the simulation that bar costs almost nothing against 0 and keeps a quarter fewer rules. Within a family keep at most the number given in table b. Never move the bar after looking.
4. Write the forecast down: the sum of the kept estimates, each times 0.5 to 0.7, because they were chosen.
5. Then 4,000 fresh games at 60+0.6 against the exact main of the tune. **Owner's decision needed:** the rule of 30 December covers tuned values, and says that new ideas keep their usual test. Each kept rule will have its own 50,000 games, so I propose the same bar, 0 or better, for bundles too.
6. In the books the gain counts shrunk. This evening's +8.9 with its forecast is +5.1 ± 3.4.

**Dropping the dead weight costs no extra games:** every later tune carries four to six *old* rules as switches between their present value and off. A rule that reads under 0 twice, or under +0.5 over 100,000 games, goes, with its code. Start with 17 and 18. There is a precedent: three December merges removed together gave +3.9 over 5,020 games.

**What would show this advice wrong:** a planted bad rule not found; or a bundle forecast at +3 or more that ends below 0. After two such cases go back to single tests.

## (g) Repeats in our training data, counted

All 21.22 billion positions of the present recipe were read, and one board in 256 (by hash) counted exactly: 80 million positions. "The same board" = the same input to the net (side to move and mirror image taken into account).
Checked against a plain count on 710,000 positions: equal. 19 minutes on two threads; the net in training beside it kept its speed. Tool and full tables: `research/small-ideas-1231/repeats/`.

**16.4 billion different boards: 22.5% are repeats, against the shogi team's 40%.** (The slice itself shows 20.0%: by chance it missed some of the most frequent openings. The per-source removal figures are corrected for that; the other shares are as counted.)

| | seen once | twice | 3 to 10 | more | repeats inside the source | repeats against everything |
|---|---|---|---|---|---|---|
| own games (three sets) | 83 to 85% | 4 to 4.5% | 3 to 4% | 8% | 9 to 12% | 12 to 13% |
| T80 (each of five months) | 71% | 4% | 5% | 20% | 25 to 26% | 30% |

- **Between sources:** 22 to 24% of a T80 month's positions are also in any one other month, 5 to 9% in one own set; 4 to 5% of own positions are in one T80 month. Inside one game: 0.3 to 0.8%.
- **Where** (share that would go):

| kept positions before it in the game | own | T80 | | men on the board | own | T80 |
|---|---|---|---|---|---|---|
| 0 to 23 | 4.7% | 52% | | 32 | 12% | 84% |
| 24 to 79 | 3.6% | 3.1% | | 27 to 31 | 2.9% | 38% |
| 80 and later | 44% | 39% | | 7 to 26 | 4.6% | 4.3% |
| | | | | 2 to 6 | 72% | 62% |

  Half of all repeats have 27 men or more, 36% six or fewer. The 62% of positions with 7 to 26 men hold 14% of them.
- **Labels inside repeats.** Scores agree: typical spread 0.005 to 0.010 of expected result in T80, 0.015 to 0.035 in own data, against 0.05 to 0.26 between boards. Results do not: 0.21 to 0.32 in T80, as much as between any such positions; 0.07 to 0.18 in own data. So one copy taken at random would swap a good average for one noisy result.

**Verdict.** By "under 5% outside the first plies" the idea is *not* closed: 12% (T80) and 16% (own) remain after the first 24. But that is the small endings. **For the middle game, 7 to 26 men, it is closed: 4.4%.** What thinning would really do is take weight off openings and tiny endings, a change of the mix of phases, and our mix changes gave nothing at full size (-0.6 [-4.5, +3.4]).
Shogi has no small endings, so its +18.8 does not carry over as it stands. My guess: +1 [0, +4]. Worth a place in bundle A, not an arm of its own.

**How, and at what cost (G)**
- **Weight 1/count and "one copy with the mean label" are the same thing for squared error, on average.** So no labels need changing: the loader keeps a record with chance min(1, k/count), k = 2.
- The boards with 10 copies or more are 49 million and hold most of the excess: a table of their hashes and counts takes about 0.4 GB, against 253 million boards and some 2 GB from 3 copies on.
- Building it: about 1 to 1.5 hours of two threads. In training: one hash and one memory read for each decoded record, under 0.2 µs against 1.5 µs a position now. Work: about a day with its review, off by default. The samples per epoch stay the same, so fewer files are not read faster.
- **Cheaper form with most of the effect:** thin by men alone (T80 at 32 men to a quarter, both sources at six or fewer to a third): ten lines, no table.

## What was read, and doubts

- **Harvest, in full:** the reviews of 30 and 31 December, history step, mistakes, leap review, both Monte Carlo notes. **In part:** plan.md, claims audit, wiki comparison, search audit, idea reports, net size, cheap net. All OpenBench results through `tried.py`. The peer analysis was not opened; the commit note of `retune-1222` mentions it as a source for hindsight, which I left out.
- **Outside:** Stockfish 18 and 19 announcements, release pages of KataGo, Viridithas and Triumviratus, README files of Coda, PlentyChess and Reckless, Gomocup 2025 and 2026, two Stockfish test pages: read through a page reader asked for words only, no code or constants. The shogi document: the parts on nets and data, from the text itself.
  Of the papers, only method or results by page reader (self-play study, small dense nets, interactions) or the abstract and search summary (the rest). **None in full.**
- **Not found:** release notes of 2026 that say which *search* change brought how much; any engine author's test of duplicates; a chess result for Muon; shogi blogs of 2026.
- The size of spread among our ideas (0 to 1.5) is the weakest number here, and the whole forecast hangs on it. Its ideas had passed a first look, and I chose the list.
- Pooled figures mix fixed nodes, short and long games, and nets of different weeks.
- Rule 14 and 16 are widely known ideas; I give them from general knowledge, without a source, and their sizes are ours.
- The shogi result on repeats is one team, one net shape, and 40% repeats. Ours has 22.5%, in other phases (section g).
