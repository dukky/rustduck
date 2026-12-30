# How we tune and test: literature review, 30 December 2026

Scope: optimisation, testing, research process, speed. Search and nets are in the two sister reviews. Proposals only: no process was
changed and no game played. Numbers marked **measured** are our own results, **simulated** come from
[`scripts/diag/tuning/process_sims.py`](../scripts/diag/tuning/process_sims.py) (stdlib, 30 s, one core), **judgement** is mine.

## 1. The answer

| | Change | Worth | How sure |
|---|---|---|---|
| 1 | **Do not gate a tuned point like an idea.** Merge it unless a match of 4,000 games at 60+0.6 is below zero | **5,400 fewer long games per tune on average** (simulated), 10,500 fewer than the last gate used (5 to 9 h of GitHub at 1,115 games/h), and +0.3 to +0.4 Elo per tune that today's rule throws away (simulated) | principle: high. Size: medium |
| 2 | **Let a tune forecast its own gain, and never throw a tune away.** The tuner's moves already say what the point is worth, to about ±3 Elo, before any gate; tunes from one start can be added together | tells us beforehand that a tune is worth +1 and not +5; the next tune keeps the last one's 24,000 games (10 fleet hours) | medium: explains three of four tunes, missed the fourth badly |
| 3 | **Wider tuning steps:** c_end 1.5 times as wide with r_end 0.0015, after one check match of 2,000 games | 24,000 games do the work of 50,000 (**about 10 fleet hours a tune**), or +2 Elo after a big net change; close to nothing if losses are far from quadratic | medium-low |
| 4 | **Drop search ideas sooner.** First step: 10% error rates in place of 5%. Second: below zero at 2,000 games is dropped, the rest stop at 6,000 and merge above +1 | first: **a quarter more Elo per game**, 5 to 10% less per idea. Second: 1.5 to 1.9 times (simulated), with more useless merges | first: high. Second: medium |
| 5 | **Give every cheap measure its value in games** before using it, `(174 / scatter)²` | move quality is worth 37 games, sibling ordering 45, wrong-side-of-the-bound 400, validation loss 2,100 for shape and length changes. Nothing under about 1,000 may close an idea | high for the formula, medium for the scatters |

**What to do with the running tune (225).** Leave it alone. When it ends, compute its forecast (item 2), combine it with tune 217, which had the
same start, and fix the rule of item 1 before the match. At 1,172 of 3,125 iterations it forecast +1.8 [-1.3, +4.9]. Expect +2 to +4 in
self-play at the end, not another +10: the start is already close to the best these parameters allow (below). Today's
`[0, 5]` gate would reject a true +2 about two times in three and a true +3 about one time in three.

### What our own tunes show (measured, new here)

| OpenBench tune | Games | Mean z² | Forecast from its own moves | Measured afterwards |
|---|---|---|---|---|
| 139, 24 Dec, new net | 20,076 | 3.23 | +5.6 [+1.5, +9.8] | +10.5 [6.2, 14.9] at 60+0.6; +2.4 [-1.6, 6.4] at 10+0.1 |
| 162, 25 Dec, same net | 24,002 | 1.47 | +1.4 [-1.6, +4.5] | +2.9 [0.5, 5.2], blended with a GPU tune |
| 164, 26 Dec, deep-only values | 19,200 | 2.98 | +2.2 [-0.2, +4.6] | **-9.5 [-16.5, -2.6]** |
| 217, 29 Dec, threat net | 24,002 | 1.72 | +1.5 [-1.0, +4.0] | +0.7 [-2.0, 3.5] |

- **The tuner's signal is real.** Tunes 217 and 225 share start and net but no games, and moved the same way: sum of z·z' over 17 shared
  parameters 20.5, against 0 ± 4.1 by chance. The later tune's gradient values the point of 217 at +2.5 ± 1.3. So 217 did not
  fail: it found about +1.5 to +2.5, and a gate built to find +5 said no.
  A cautious reading of all the evidence (forecast with 2 Elo of doubt about time control, plus its gate) is +0.9 ± 2.4, 78% above zero.
- **Why +10.5 and then +0.7.** Fitted to the two pairs of tunes, one step c away from its best value costs a parameter about
  0.75 Elo [0.3, 1.3]. About 0.7 Elo a parameter could be won on 24 December and about 0.2 on 29 December. The first
  tune cleaned up values that had waited long for one; later ones only follow what the net moved. **Expect +2 to +4 per tune from now on.**
- **The miss (164) had a cause we can avoid.** Main took the joint tune (162) between that tune and its gate, and four overlapping values were
  corrected by hand. The point that was tested had never been tuned. That this caused the loss is a guess; the rule costs nothing:
  *gate a tuned point against the exact commit it was tuned on.* It is also why item 1 keeps a match and does not merge blindly:
  if one tuned point in five is broken, merging untested keeps under a third of the Elo that the short match keeps (simulated).

### The checks behind items 1 to 4 (simulated with our noise: 171 Elo/√games at 60+0.6)

**Acceptance rules.** "Elo" is the true gain merged. Existing cap rule included in "today".

| Rule | Search ideas N(-0.5, 2.5): games, Elo per 100,000 games | Poorer ideas N(-1.5, 2.5) | Tuned points N(1.8, 1.8): games, Elo per tune | Tuned, 1 in 5 broken |
|---|---|---|---|---|
| Today: [0, 5], 5% errors, cap 19,656 | 6,978 · 6.1 | 3.5 | 9,400 · 1.29 | 0.97 |
| Same, 10% errors | 5,141 · 7.7 | 4.3 | 6,900 · 1.20 | 0.99 |
| Drop below 0 at 2,000; else 6,000, merge above +1 | 4,010 · 11.5 | 5.3 | 4,800 · 1.36 | 1.10 |
| Fixed 4,000, merge above 0 | 4,000 · 12.6 | 2.7 (worse than today) | **4,000 · 1.66** | **1.31** |
| Merge untested | - | - | 0 · 1.78 | 0.40 |

The prior for ideas is fitted, roughly, to our queue (22 long gates of 26 Nov to 16 Dec: mean +0.8, spread 3.6; 18 since: -0.5, spread 5.4; both include a few large losses).
The gain of the looser rules shrinks when ideas are poor, and they let in more merges that are truly below zero (20 to 30% instead of 4%, nearly all by
less than 3 Elo). If each merged idea also costs 0.3 Elo in upkeep and clutter, the second step is still 1.2 to 1.7 times today's rule. For tuned values no code is added, which is why the loose rule belongs there first.

**Tune design** (20 parameters, 0.75 Elo a step, quadratic loss):

| Games | After a small change (4.2 Elo to win): today / c × 1.5 | After a big one (13.5 to win): today / c × 1.5 |
|---|---|---|
| 12,000 | +1.8 / +2.9 | +6.5 / +10.3 |
| 24,000 | +2.8 / +3.5 | +9.8 / +12.5 |
| 50,000 | +3.5 / +3.7 | +12.3 / +13.0 |
| 100,000 | +3.7 / +3.8 | +13.0 / +13.1 |

(r_end 0.002 throughout this table.) Why it helps: the signal per game grows with c², the noise does not. The catch: with half of the loss growing as the fourth power, the
advantage falls to +0.2. Every source warns that asymmetry sets the limit. **Check first:** 2,000 games of random corners at ±2c against the centre. The fit predicts -60
[-24, -104] Elo; ±7.6 is precise enough to replace our rough 0.75 and to choose c. Beyond 50,000 games a tune buys next to nothing.

**Is the forecast honest?** On simulated tunes it reads 0.4 to 1.7 Elo low at our estimated step cost, up to 5 low if steps cost 2 Elo or more; its error is 0.5 to 2.5. It is a self-play number at the tune's time control. Three hits
out of four real tunes is weak evidence. Trial (judgement): write the forecast down before the next three gates, drop the method if two miss their joint 95% range.

### Order of adoption (proposal)

1. Before 225 ends: write the rule of item 1 and the forecast into its row. No code beyond the script here.
2. Queue mode for tuned points, and 10% errors for `ltc`: two settings (`log(9)` for `log(19)`), one reviewed branch. Leave nets and correctness fixes as they are.
3. The 2,000-game corner match before the next tune; then choose c.
4. A "worth in games" column in the list of cheap measures.

## 2. Answers to the questions

### Tuning

- **SPSA stays.** It is the right shape for 15 to 25 parameters that start near their best. CLOP beat the other methods in its author's tests on smooth functions of 1 to 10 dimensions,
  and SPSA with hand-picked constants converged as fast on the one problem where it was shown. AlphaGo's Bayesian tuning had 3 to 10 parameters, 50 games a
  point and gains of about 100 Elo to find. We look for 0.2 Elo a parameter; no surrogate model can see that from single points.
- **Limits.** For quadratic losses the error of any method falls no faster than d²/games (Shamir 2013). In our numbers: dimension is cheap in signal (all
  parameters are tested in every game) but each adds random walk. The floor is about 347 × d × (1 − draws) × r / 8: 0.4 Elo for 17 parameters at r 0.002 (Van den Bergh).
- **Step size.** Kiiski, who brought the method to chess: the two sides should differ by 1 to 3 Elo for one parameter. Fishtest: "a few Elo". In a quadratic valley that difference depends on the distance from the best value: ours is about 3 Elo at a distance of one c, and about 1.5 where we start now.
  Spall: with much noise take a larger c and a smaller a. All three point the same way as item 3.
- **Pairs per point.** Theory says one pair for each random direction (Kocsis and Szepesvári, eq. 7). We play 8. In our case the loss is under 5% (own estimate: the other parameters' signal is tiny beside game noise). Leave it.
- **Stopping.** The running rule (stop at 12,000 games if mean z² is under 0.80) misses most useless tunes: with 17 parameters and no signal at all it stops only about 3 in 10 (chi-square). A better one: stop when the
  forecast's upper end is under +1.
- **How to know that a tune will fail.** (a) Nothing changed since the last tune: little to win. (b) Values that act on under 1% of decisions. (c) Base changed under it. (d) Forecast under +1.
- **Which parameters.** Those that moved the same way in several tunes: null-move base and child-evaluation reduction up, priority reduction and aspiration window down.
  `CorrLimit`, `NmpDepthMul1024`, `LmpLimitD2` showed nothing in 20,000 games and were rightly dropped. AlphaGo's team re-expressed two entangled parameters so that they became independent, and hand tuning had failed there: look at `LmrTableDiv` with `LmrTableBase`.
- **Time control.** Nothing I read measures transfer between chess time controls. Ours: the 20+0.2 tune gave +2.4 at 10+0.1 and +10.5 at 60+0.6. Keep 20+0.2.
- **Common random numbers** pay when both sides share their luck. Reversed colours already do that; our own study found nothing left (0.01% of the variance).
- **CMA-ES, evolution strategies, population-based training.** The mirrored-sampling evolution strategy *is* SPSA (Salimans says so). Rank-based variants throw away information when every result is nearly a coin toss. Population-based training is for schedules of training runs. None is worth trying here.

### Testing

- **Keep SPRT, pentanomial pairs and unbalanced openings.** Sequential testing with Gaussian data cannot be improved much at fixed error rates; what can be improved is *the error rates asked for*.
- **Accept by expected gain, not by significance.** Azevedo and others (Proposition 1): with limited testing capacity the best rule merges whatever has a positive expected value given
  data and prior. Goldberg and Johndrow at eBay and Feit and Berman reach the same rule. Schmit and others, "paradox of power": when ideas are plenty, the best programme gives up early and misses many good ideas. When ideas are few and good, as with tunes, patience pays.
- **Always-valid and e-value methods** let anyone look at any time, at the price of intervals up to twice as wide. We have fixed rules and a machine to follow them. Not needed.
- **Several candidates at once.** Halving (Karnin; Hyperband) suits variants of *one* idea: 8 variants, drop the worse half three times. For unrelated ideas our own complement design (21 Dec: 49 to 65% fewer games in simulation) is better and still waits for its calibration match.
- **Winner's curse.** Merged results read high because they were chosen. Shrink before adding up: with a true spread of 2.5 Elo, count 0.68 of a result from 10,000 long games and 0.46 of one from 4,000. False-discovery control adds nothing: we act on each result once.
- **Screen plus final.** Data from a screen at the *same* conditions may be counted in the final test; ours differ in time control, so they may not. A screen earns its place only by its worth in games (item 5).
- **Self-play to rating.** Now +30 against +16. Normalised Elo explains part: Elo at equal superiority shrinks with √(share of decisive games), and 29% against 47% gives 0.79. The rest (0.3 to 0.55 measured) is not explained by draws.
  Papers on non-transitive games (Balduzzi; Czarnecki) say cycles are smallest among the strongest players, so they are an unlikely cause. Open question; a match against two or three fixed strong engines answers it, more self-play does not.
- **Draws in rating models.** Elo's formula quietly assumes the Davidson draw model at 50% draws (Szczecinski and Djebbi). Our ladder has far more. Refit one stored ladder with a free draw parameter; no games needed. The 17 December check found 6 Elo between the two fits for one engine.

### Research process

- **Why our cheap measures failed.** A stand-in works only if the change acts on the result *through* it (Prentice; Athey and others). Validation loss carries the effect of a longer training; it does not carry the effect of *changing what is learned*. That is our table of 22 December: scatter 3.8 for shape and length, 7.2 for data
  and target changes. Bing found the same: no evidence that offline tests predicted live results.
- **Noise makes good proxies look bad and bad ones good.** The correlation that counts is that of the *noisy* proxy with the *true* effect (Tripuraneni), and a plain correlation over many weak tests is biased however many there are (Netflix). So: remove both error variances first, hold out whole families, freeze, predict, then look.
- **Power.** With one idea in five good and 20% power, half of all "discoveries" are false (Button). Significant results from weak tests are too large by construction (Gelman and Carlin). For our ceiling tests: bar and zero at least two half-widths apart, otherwise the outcome is "inconclusive". The blind review says the same.
- **Portfolio.** How thin to spread depends on the tail of the gains. Bing: 2% of ideas gave 75% of the gain, hence many small tests. Our search ideas have thin tails (spread about 3, no surprise win since November), our nets fat ones (+25, +12). So spread small tests over *net* ideas, and use tunes or complement matches for search constants.
- **Automated design** (AlphaEvolve) needs a cheap, exact score. Ours costs thousands of games a proposal. Not now.

### Speed

- Nothing here beats what is done. Profile-guided builds: in. BOLT gave 7 to 15% on top of profile-guided compilers with huge code; ours: +0.1 ± 1.3 and -1.9 ± 1.7%, closed. Large pages: in (their 7.7% at Google; ours +4 to 6%).
- **Prefetching** wins big (2 to 3 times) only where many lookups are known in advance and can overlap. A search knows one or two addresses ahead. Tried several ways, 0 to 2%.
- **SIMD-tagged hash buckets** (Swiss tables) save cache lines on long probes; a chess table has one short bucket in one line. No gain expected.
- **Superoptimisers** (STOKE, Souper, AlphaDev) shorten short, straight code. Our cost is memory and wide vector work. No.
- **Worth keeping:** code placement alone can shift timings by more than the gains we look for (Mytkowicz; Curtsinger and Berger). Our rule of 27 December (repeated runs of one binary carry a steady placement effect) is right. Time two or more builds with different layout for any claim under 1%.

## 3. Not worth changing

SPSA itself; 8 pairs per point; 20+0.2 for tuning; reversed colours; pentanomial scoring; the UHO book; the SPRT's form; opening-based variance reduction; always-valid statistics; false-discovery control; BOLT, superoptimisers, prefetch rounds; tunes beyond 50,000 games.

## 4. What was read

"Full": the whole text apart from references and long proofs. "Parts": the sections named. "Abstract": abstract or summary only, and used for nothing above except as marked.

| Source | Read | Verdict for us |
|---|---|---|
| **Tuning** | | |
| [Van den Bergh, theory of chess SPSA](https://github.com/vdbergh/spsa_simul/blob/master/doc/theoretical_basis.pdf) and the simulator's README (no code) | full | The most useful source: exact convergence and noise floor; item 3 and our simulation rest on it |
| [Fishtest mathematics page](https://official-stockfish.github.io/docs/fishtest-wiki/Fishtest-Mathematics.html) | tuning section | c should make "a few Elo" of difference |
| [Kiiski, Stockfish's tuning method, 2011](https://www.chessprogramming.org/Stockfish's_Tuning_Method) | full | 1 to 3 Elo between the sides; 30,000 to 100,000 games; "random walk takes over" |
| [Ivec and others 2022, Bayesian SPSA](https://arxiv.org/abs/2205.15602) | method, results | At 16 parameters 1.93 against 1.90 of 2 Elo in simulation; one real run. Not worth new code |
| [Spall 1998, implementation](https://www.jhuapl.edu/SPSA/PDF-SPSA/Spall_Implementation_of_the_Simultaneous.PDF) | pp. 820-821 | High noise: larger c, smaller a. Our alpha, gamma and A follow it |
| [Spall 1998, overview](https://www.jhuapl.edu/SPSA/PDF-SPSA/Spall_An_Overview.PDF); [2000, adaptive](https://www.jhuapl.edu/SPSA/PDF-SPSA/Spall_TAC00.pdf) | parts: method; introduction | Averaging the path does not help while the path still moves one way, which is our case. Second-order version costs twice the games |
| [Kocsis and Szepesvári 2006](https://www.jhuapl.edu/spsa/PDF-SPSA/Kocsis_Szepesvari_MachineLearning06.pdf) | introduction, sections 2.5, 3, 6 | One evaluation per direction; shared luck. Plain SPSA failed in their poker program, the variance-reduced one worked |
| [Coulom 2011, CLOP](https://www.remi-coulom.fr/CLOP/CLOP.pdf) | full | Good for a few parameters; keep for a single stubborn one |
| [Chen and others 2018, Bayesian optimisation in AlphaGo](https://arxiv.org/abs/1812.06855) | full | Works where 50 games show something; retuned at every version |
| [Shamir 2013](https://arxiv.org/abs/1209.2388); [Jamieson and others 2012](https://arxiv.org/abs/1209.2434) | introduction and theorems | No method escapes d²/games for quadratics |
| [Hvarfner and others 2024](https://arxiv.org/abs/2402.02229); [Lucas and others 2018, NTBEA](https://arxiv.org/abs/1802.05991) | abstract, conclusion or introduction | Bayesian methods in many dimensions; not at our noise |
| [Salimans and others 2017](https://arxiv.org/abs/1703.03864); [NES](https://arxiv.org/abs/1106.4487); [CMA-ES tutorial](https://arxiv.org/abs/1604.00772); [Cauwet 2014](https://arxiv.org/abs/1404.2553) | parts: method; 3.1-3.3; aims; abstract, conclusion | Same gradient estimate as SPSA, or rank-based and wasteful here |
| [Population-based training](https://arxiv.org/abs/1711.09846) | section 4 | Needs 20 or more runs side by side. No |
| [Hyperband](https://arxiv.org/abs/1603.06560); [irace guide](https://cran.r-project.org/web/packages/irace/vignettes/irace-package.pdf) | section 3; skimmed | Halving is right for variants of one idea |
| **Testing** | | |
| [Van den Bergh, normalized Elo](https://www.cantate.be/Fishtest/normalized_elo_practical.pdf), [GSPRT](https://www.cantate.be/Fishtest/GSPRT_approximation.pdf), [SPRT of a Brownian motion](https://www.cantate.be/Fishtest/sprta.pdf) | full | What we do is right; length formulas used here |
| [Azevedo and others 2019, A/B testing with fat tails](https://eduardomazevedo.github.io/papers/azevedo-et-al-ab.pdf) | sections 1-3, parts of 4, 5.3 | **The basis of item 1**: merge if the expected value is positive |
| [Schmit and others 2018, experiment-rich regime](https://arxiv.org/abs/1805.11754) | sections 1-4 | **The basis of item 4**: give up early |
| [Feit and Berman 2019, Test & Roll](https://arxiv.org/abs/1811.00457); [Goldberg and Johndrow 2017](https://arxiv.org/abs/1710.03410) | introductions | Best test size is far below the classical one when noise is large |
| [Deng and others 2016](https://arxiv.org/abs/1602.05549) | introduction, theorem 1 | Bayesian stopping is sound if the prior is |
| [Johari and others](https://arxiv.org/abs/1512.04922); [Howard and others](https://arxiv.org/abs/1810.08240); [Ramdas and others](https://arxiv.org/abs/2210.01948); [Grünwald and others](https://arxiv.org/abs/1906.07801) | introductions | Always-valid methods: not needed |
| [Lewis 2023, group-sequential tutorial](https://arxiv.org/abs/2303.01040) | sections 1-2 | Same family as our waves with a cap |
| [Kaufmann and others 2016](https://arxiv.org/abs/1407.4443); [Karnin and others 2013](http://proceedings.mlr.press/v28/karnin13.pdf); [Russo 2016](https://arxiv.org/abs/1602.08448); [Bubeck and others 2009](https://arxiv.org/abs/0802.2655) | parts; parts; introduction; abstract | Best-of-several tests; halving is enough |
| [Javanmard and Montanari 2017](https://arxiv.org/abs/1603.09000) | abstract | False discovery control for streams; not our problem |
| [Efron 2011](https://efron.ckirby.su.domains/papers/2011TweediesFormula.pdf); [Deng and others 2021](https://microsoft.com/en-us/research/uploads/prod/2021/06/PostSelectionKDD2021.pdf) | introduction; parts | Shrink chosen results |
| [Szczecinski and Djebbi 2019](https://arxiv.org/abs/1910.06081); [Glickman on Zermelo](http://www.glicko.net/research/preface-z28.pdf); [Coulom, WHR](https://www.remi-coulom.fr/WHR/WHR.pdf) | parts; parts; abstract | Elo assumes 50% draws; check our ladder fit |
| [Balduzzi and others 2018](https://arxiv.org/abs/1806.02643); [Czarnecki and others 2020](https://arxiv.org/abs/2004.09468); [Jones 2021](https://arxiv.org/abs/2104.03113) | introductions | Cycles exist, least at the top |
| TalkChess, Laskos on unbalanced openings ([2016](https://talkchess.com/viewtopic.php?p=684838), [2017](https://talkchess.com/viewtopic.php?p=720979)) | the linked pages | Supports the kind of book we use; forum results |
| **Process** | | |
| [Athey and others, surrogate index](https://arxiv.org/abs/1603.09326) | introduction | When a stand-in is valid, and that it must be checked |
| [Tripuraneni and others 2023, proxy metrics](https://arxiv.org/abs/2309.07893) | sections 1-2 | **The basis of item 5** |
| [Bibaut and others 2024, many weak experiments](https://arxiv.org/abs/2402.17637) | sections 1-4.1 | Remove the noise before correlating |
| [Gelman and Carlin 2014](http://www.stat.columbia.edu/~gelman/research/published/retropower_final.pdf); [Button and others 2013](https://www.gwern.net/doc/statistics/bias/2013-button.pdf) | parts | Weak tests exaggerate |
| [AlphaEvolve 2025](https://arxiv.org/abs/2506.13131) | method | Needs a cheap exact score |
| **Speed** | | |
| [BOLT](https://arxiv.org/abs/1807.06735); [Newell and Pupyrev](https://arxiv.org/abs/1809.04676) | parts of evaluation; abstract, conclusion | Pays on huge code, not ours |
| [Mytkowicz and others 2009](https://users.cs.northwestern.edu/~robby/courses/322-2013-spring/mytkowicz-wrong-data.pdf); [Curtsinger and Berger 2013](https://people.cs.umass.edu/~emery/pubs/stabilizer-asplos13.pdf) | introductions | Placement noise is real; time several layouts |
| [Ainsworth and Jones 2017](https://www.cl.cam.ac.uk/~sa614/papers/Software-Prefetching-CGO2017.pdf); [Chen and others 2004](https://www.pdl.cmu.edu/ftp/Database/icde04.pdf) | parts; abstract, conclusion | Needs many known addresses |
| [Hunter and others 2021, large pages](https://www.usenix.org/system/files/osdi21-hunter.pdf); [Richter and others 2015, hashing](https://www.vldb.org/pvldb/vol9/p96-richter.pdf); [Swiss tables design notes](https://abseil.io/about/design/swisstables) | introductions; design page | Done, or does not fit |
| [STOKE](https://arxiv.org/abs/1211.0557); [Souper](https://arxiv.org/abs/1711.04422); [AlphaDev](https://www.nature.com/articles/s41586-023-06004-9); [Elsen and others 2019, sparse kernels](https://arxiv.org/abs/1911.09723) | introductions, results tables, conclusions | Short scalar code, or phones |

**Not obtained:** Jennison and Turnbull's book; Lee and Shen 2018 (paper); Glasserman and Yao 1992 and Kleinman, Spall and Naiman 1999 (known through Kocsis); Kocberber's AMAC paper (site refuses); Breuker's thesis.

## 5. Weak points of this review

- The step cost of 0.75 Elo comes from two pairs of tunes, assumes the same cost for every parameter and a quadratic valley. The 95% range is wide.
- The forecast has four real cases. The seemingly good fit was seen after the results were known.
- The prior for search ideas is fitted to tests that had already passed a screen or a review.
- All simulated gains are self-play Elo at the time control of the test. The list has shown about a third to a half of it.
- Tune data are OpenBench's public digests, saved beside the script; tune 225 as read on 30 December, about 21:50 UTC.
