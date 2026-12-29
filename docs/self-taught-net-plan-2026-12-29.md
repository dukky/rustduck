# A net taught by its own search's mistakes: the plan (29 December 2026)

Planning only. No training, no games, no new searches. For the owner's decision on 30 December.

## Summary (one page)

**The idea.** Our net learns from quiet positions, each counted alike. The search asks it about others, and a wrong answer there makes the search cut, skip or stop wrongly. Find those places, value them by a deeper search of our own, train on them, repeat with every net.

**What I measured tonight,** from 15,613 places in the new net's search trees that two outside engines had already judged (`net-gain-1229`):
- The net is on the wrong side of the search's limit, by at least 5 hundredths of a point, at **10%** of the places. These hold **95%** of the whole damage.
- Most of these are in quiescence, which goes on to look at captures and may repair them. **About 2%** are errors nothing repairs: a cut or a skipped move.
- **The places can be foretold.** One fifth of the positions, picked from the position alone and before any search, holds **60%** of the damage. A random fifth holds 20%.
- **Do not train on the mistakes alone.** In 79% of them the net was too low for the side to move. A net fed only those would learn "whoever is to move stands better". So we pick by *kind of position*, and keep the right answers of that kind too.

**So the bet changes shape:** not "collect the mistakes" but "learn more often from the kinds of position where mistakes cost most".

**The steps, each able to stop the next**

| Step | What | Cost | Stops if |
|---|---|---|---|
| 0 | What quiescence repairs; how good the labels are | under 1 h of one server | picked fifth holds under 40% of the damage left |
| **1** | **Killing test in games, no training:** a free better answer at the picked fifth, or at a random fifth | about 60 core-hours, 1.5 to 2 h of our servers | picked is not 25 Elo better than random |
| 2 | Ten-minute training trial | 1 to 2 h of servers, minutes of card | damage on unseen places does not fall |
| 3 | Two small nets: picked and random | 15 h of servers for labels, 5 to 6 h of our card, 2 h of games | picked does not beat the plain net |
| 4 | Second seed, then a second round | 13 to 16 h of servers, 10.6 h of card | second round gains nothing |
| 5 | Full net | $3 to $5 rented, or 16 h at home from a saved stage | – |

**Odds** (judgement): useful gain in long games, +5 or more: **25%**. +40 or more: **3%**. Step 1 passes: about 50%.

**Why not higher:** the same idea in a cruder form failed on 22 December, and our gain must come from a net of the same size.

**The decision:** may steps 0 and 1 run as soon as the tune gives the servers back? They cost no money and no card time. Nothing after them starts without a second yes.

---

## 1. What a consequential error is

**Definition.** A place in the search tree where the static value leads to a decision that the true value would not, and where it costs something.
- *Place*: a position the search asks the net about, with its use (stand pat, reverse futility, null move, futility) and its limit (beta).
- *Wrong*: value and truth lie on different sides of the limit that use looks at.
- *Cost*: distance from truth to the limit, in hundredths of a point of expected score. "Consequential" = 5 or more.
- *Unrepaired*: the search acts at once (cuts, or leaves a move out). A stand pat below beta is not one: quiescence goes on to captures.
- A wrong root move is the final harm. It is too rare and too dear to collect by, so it serves only as a check (step 0).

This cost, summed over tree places, is measure M2 of `net-gain-1229`. Over 30 pairs of our nets it follows Elo about as well as any measure we have: about 3.6 Elo for each percent, scatter 8.6 Elo; foretelling families it had not seen, 8.7 against 19.4 for the usual loss. The gain in scatter over the loss is not proven (interval −6.4 to +1.8).
The new net has 15% less of it than the old one and won +56. **Warning:** that line was found on nets never trained on tree places. Train on them and the measure may improve without Elo. Games decide.

**What the stored data say** (`research/self-taught-1229/errors.py`, output beside it; tree of the new net, 100,000 nodes a search)

| | share of places |
|---|---|
| wrong side at all | 17.4% |
| cost 5 or more | 10.2% (both judges: 9.3%) |
| cost 20 or more | 5.1%, holding 75% of the damage |
| acts wrongly, cost 5 or more: all uses | 7.2% |
| of that: stand pat below beta though won | 5.1% |
| stand pat cuts / futility / reverse futility / null move entry | 1.1 / 0.7 / 0.3 / 0.1% |

**Damage held by the top places**

| chosen | found by one judge, scored by the other | foretold with limit and use, no search | foretold from the position alone | nearest the limit |
|---|---|---|---|---|
| 5% | 73% | 25% | 24% | 7% |
| 10% | 91% | 43% | 44% | 13% |
| 20% | 97% | 71% | 60% | 27% |

- For the unrepaired errors a fifth holds 82% (limit and use known) or 49% (position alone).
- The position-only forecast uses hanging pieces, pins, material, the value itself, and how far the old and new net disagree. It is a straight-line fit, made on half the openings and tested on the other half.
- This matters: the net never sees the limit. Only what can be read from the position can be taught.
- An enemy piece hangs at 25% of places and at 41% of the errors. So "tactical" is part of it, not all.

**How the search finds them cheaply**
1. Search ordinary positions from our own games for 100,000 nodes. It asks the net about 63 times per 100 nodes (one place in 12,000 gave 31,446 from 6,000 searches).
2. Take one asked place in 125, by a hash of the position: 500 a search, **200 nodes each**.
3. Work out the forecast from the position. Keep by chance in proportion to it. No search yet.
4. Label what is kept (section 2).

**How many an hour.** Speeds from `docs/rented-machines-2026-12-29.md` and plan.md: eight servers together about 22M nodes/s, our card 12.4M, the rented 64-core machine 40M. Best case, all machines ours and busy; expect a third less.

| | nodes each | eight servers | our card | rented 64 cores |
|---|---|---|---|---|
| picked by kind, labelled at 5,000 (one candidate in five kept) | 6,000 | **13M an hour** | 7.4M | 24M |
| random places, labelled the same | 5,200 | 15M | 8.6M | 28M |
| confirmed mistakes, cost 5+ (10%; check at 1,000 nodes, label at 5,000) | 17,000 | 4.7M | 2.6M | 8.5M |
| confirmed unrepaired mistakes (2%) | 65,000 | 1.2M | 0.7M | 2.2M |

The card's program plays and labels but does not yet collect places. Collection is a sixth of the work and can stay on processors.

**Regression to the mean: two different traps**
1. *Noise of the judge.* Pick where value and search disagree, and you also pick the search's own mistakes. Cure: **never label with the search that picked.** With one outside judge picking and the other measuring, cost fell only from 26.2 to 24.5, and the second agreed on the side in 96%. So with strong judges this trap is small. With our own short searches it will be larger; step 0 measures it. The two judges may also share errors.
2. *Picking by the answer.* This is the worse one, and a perfect judge does not cure it. If only the cases where the net proved wrong are kept, the average answer for that kind of position is bent. Measured: truth minus value is +0.11 over all places and **+0.30** over the picked ones. Cure: pick by what is known **before** the answer, and keep every answer.
   For a squared error this leaves the right answer for each position unchanged; it only moves the net's attention.

Our own search shares our net's blind spots, so some mistakes will not be found. Outside engines check a sample. They never supply labels.

## 2. Labels, share, and protecting quiet play

- **Label:** a fresh search of **5,000 nodes** by today's main, own empty tables, not the tree it came from. 20,000 nodes barely helped before, and five times more positions did far better (27 November, plan.md). Step 0 tests 5,000 against 20,000 at these harder places.
- **Extra cost:** ordinary positions come free with the games, at 5,000 nodes each. Picked ones cost 6,000 nodes on top, 1.2 times as much. Lc0 positions cost only the download.
- **Check:** 5,000 places judged by the two outside engines at 300,000 nodes. The 5,000-node label must be clearly nearer to them than the net's value, at least 30% less squared error at the picked places. If not: 20,000 nodes and a quarter of the positions.
- **No game result.** These places never occurred in a game. They are trained on the score alone, the rest stays half score, half result. The trainer needs this as a setting per file. Both arms have it, so it cannot favour one.
- **Captures stay in.** Checks stay out (the search never asks there), mate scores too.
- **Share: 8% of what the net reads.** The trial of 22 December used 22%, read 12 times, in a 256-wide net, and quiet positions got 5.9% worse. In proportion, 8% would cost 2%. In our real shape it should be far less: a small net with 30% fewer Lc0 positions was only 0.76% worse on them and played level (`captures-net-1229`). That 0.76% is the limit in step 3.
- **Repetition, not weights.** Each picked position is read about 5 times, near the 4 passes found almost free elsewhere ([paper](https://arxiv.org/abs/2305.16264)). Weighting single positions by their own error is the second trap.
- **Quiet play:** 92% is today's mix, untouched. Forecast chances have a floor, so no kind is missing. Old picked data is kept in later rounds.

## 3. The tests that can kill it before any training

### Step 0: three numbers (under an hour on one server)
The Mac was on battery tonight, so I ran no searches. These numbers are open:
1. How much of "stand pat below beta though won" does quiescence repair? Same 15,613 places, run quiescence, compare again.
2. Forecast from the position alone, on the damage that is left.
3. Label check, as above. And for 300 root moves that a deeper search calls wrong: does correcting picked places repair more of them than correcting random ones?

**Stop** if the picked fifth holds under 40% of the damage left (random: 20%).

### Step 1: the ceiling in games
**Lesson of `tactical-rank-1229`.** Its first test replaced the value at tactical nodes by a free 500-node search: +106. That flattered the idea three ways:
- The free search looks deeper than the node it serves. That buys search, which no net can give.
- The value went all the way to the truth. The best nets known remove about a third of the squared error. Moving a *fifth* of the way removes 36%.
- There were 1.9 times as many tactical nodes as quiet ones. The fair pair was +87 for tactical and +105 for quiet: no advantage.

And one fault the other way: thinning nodes at random valued neighbours in two ways, which hurt that arm.

**So here:** 10,000 counted nodes a move, value moved a fifth of the way to a free 500-node search, in quiescence too.

| Arm | Where | Games against main |
|---|---|---|
| P | the fifth the position-only forecast picks | 1,000 |
| R | a random fifth, chosen by pawn structure so that neighbours go together | 1,000, same openings |
| S | as P, each correction taken from another picked place | 100, must lose |
| plant | main with 15,000 nodes | 200, must win |

- The forecast is frozen first, and uses nothing the free search finds. Counts of corrected nodes in P and R must agree within 10%.
- **Pass: P minus R at least +25 with the lower end above zero, and P at least +40.** Expected interval of the difference about ±20 (360 pairs gave ±32).
- Otherwise **closed**, whatever P alone shows. If R does as well, the advice is "a better net everywhere", and section 6's second direction takes over.
- What is still flattering: the correction always points the right way. That helps P and R alike, so the *difference* is honest. P alone is an upper value, not a forecast.
- **Cost:** about 630,000 free nodes a move, 1.8 s at the 360,000 nodes/s seen on a small server, about 105 s a game: **about 60 core-hours.** Eight servers: 1.5 to 2 h. One 8-core server: about 8 h.

**Offline forerunner, done tonight.** Same fifth-of-the-way move, towards one judge, scored by the other:

| corrected | whole damage falls by | unrepaired damage falls by |
|---|---|---|
| everywhere | 52% | 53% |
| random fifth | 10% [8, 12] | 12% [8, 17] |
| picked from the position alone | **32%** | **31%** |
| picked with limit and use | 42% | 48% |
| only realised errors (10.6% of places) | 52% | 50% |

So picking is worth about three times random *on paper*. This does not say it wins games; the tactical study is the reason for doubt. The last row shows how strongly an oracle flatters: it corrects only where correction pays.

### Step 2: can it be taught? (minutes of card)
Continue one existing small net at a low rate for 150M positions with P's mix, and again with R's (10M labels each: about 1.4 h of all servers).
- On unseen openings, damage by outside judges must be at least 3% lower with P than with R, and loss on quiet positions at most 0.76% worse than the start (the tolerance of `captures-net-1229`).
- Short continuations have misled us (lambda). So this may **stop** the idea only if damage does not fall at all. It can never pass it.

## 4. The first small-net test (step 3), fixed beforehand

**Shape:** the shipped one at a tenth of the length (`h1024-rel512c`; 6.83 billion positions read). Same seed, length and trainer in every arm.

| Arm | The 8% (546M reads, 109M different positions) | Tells |
|---|---|---|
| Base | today's mix; this net exists | does it help at all? |
| **R** | random places from the search, 5,000-node label, score only | position source and label |
| **P** | places picked by kind, same label, same count | **does "consequential" matter?** |
| O, only if R beats Base | ordinary positions of our own games, relabelled the same way | is it only the labels? |

- **Labels:** 218M; 1.2 x 10^12 nodes. Eight servers 15 h; or our card 27 h; or the rented 64 cores 8.5 h, $3.1. A rented RTX 5090 (about 105M nodes/s, estimated) 3.2 h, about $1.50.
- **Card:** 6.83 billion at 0.72M/s is 2.6 h a net: **5.3 h for two**, 7.9 h with O.
- **Games:** 100,000 nodes a move, 4,000 each: P against Base, R against Base, P against R. A match is about 5 x 10^10 nodes, 40 min of all servers. Interval ±6.
- **No games if** quiet loss is more than 0.76% worse than Base, or damage on unseen places is not lower than Base.

| Result | Then |
|---|---|
| P beats Base (lower end above 0, +5 or more) **and** P beats R (+5 or more, lower end above 0) | second seed of P and R; both seeds together must keep both lower ends above 0 |
| P beats Base, P level with R | "consequential" adds nothing. Keep the cheaper R, run O, treat it as a data change |
| P level with Base | closed. No other shares, no other weights |
| P beats Base but only one seed holds | closed; not a third seed |

A difference of 5 is at the edge of what 4,000 games see. We accept missing a small gain.

**The second round (step 4).** New places from the search *with net P*, forecast refitted. 109M new labels in all, half of them for the control.
- **P2:** 8% share, half old picks, half new. **P1+:** the same count, but the new half again from the *old* net's search. Without it, a gain could be merely more data.
- P2 against P1+, 4,000 games. **+5 with the lower end above 0:** the loop is real, use it with every net. Level: one round is enough, the loop is dropped. That verdict costs about 8 h of servers for labels, 40 min of games and 5.3 h of card.
- Then one match on the clock at 10+0.1, P2 (or P) against Base: must not be below zero. The shape is the same, so speed should be too.

## 5. The full net (step 5)

109 billion positions read, prices of 29 December:

| Card | Time | Price |
|---|---|---|
| RTX 5070 Ti | about 15 h | **$2.60** |
| RTX 5090 | 8 to 9 h | $3.60 to $4.50 |
| our GTX 1080 Ti, last stages only (40.7 billion) | about 16 h | power |

- **8% of everything would need about 1.5 billion labels,** 115 h of all servers. Too much. So picked positions go only into the **last stages**: 3.3 billion reads, 400M labels read 8 times. That is 30 h of all servers, or about 6.5 h on a rented 5090, about $3.
- The picked 109M of step 3 and the 55M to 109M of the second round can be reused. Then about 200M remain, half the cost.
- If the threat net's main stage was saved, only the last stages need training, at home, without rent. **To check first.** Such a net must be compared with one continued the same way without picks.
- **Must be ready:** steps 3 and 4 passed; score-only setting per file in the card's trainer; the trainer's busy main thread repaired; a held-out set of places with outside judgements that is never trained on; new files as copies, nothing overwritten.
- **Gate:** 8,000 games at 10+0.1, then 60+0.6 on GitHub, then the ladder. The tune follows the net.
- **Money:** the standing rule is no new Vast money. The rest of the credit, about $2.33, does not safely cover a full run. That needs the owner's word.

## 6. What the three results change

| Result | Good | Neutral | Bad |
|---|---|---|---|
| **Captures net** (tonight; 10.5% of reads are captures) | lower end above 0. Missing kinds matter. Base for step 3 becomes the captures mix; steps 0 and 1 still run | interval holds 0. Expected 3 times in 4 by its own design. No change: it adds *played* captures with Lc0 labels, not places our search asks about | upper end below 0. Noisy positions hurt quiet play. Share drops from 8% to 4%; step 2 becomes binding |
| **Which decisions make the +56** (tomorrow) | mostly uses that act at once: stand pat cuts, reverse futility, futility. The forecast is fitted to **unrepaired** damage | spread over all uses, or mostly quiescence. Fit to the damage left after quiescence. Same plan | mostly reductions, or only all uses together. Then the wrong side of a limit is not the cause. **Hold after step 0** and define the error anew |
| **Second own-score net** (tomorrow; first was +7.0 [1.1, 13.0]) | both seeds together above 0. Our own labels are good enough; blend them into the 92% of every arm, Base too | together level but not below. Own labels harmless. No change | second clearly below 0. Our labels add our own errors. Step 0's label check becomes the gate; 20,000 nodes, a quarter of the positions |

**Together**
- *Two or three good:* steps 0 and 1 at once, step 2 and 3 straight after a pass.
- *One good:* steps 0 and 1 only, then ask again.
- *None good, none bad:* steps 0 and 1 still, because they are free and decide more than the three results do.
- *Decisions bad, or two bad:* step 0 only, and the second direction starts.

This is softer than plan.md's "two of three". The captures net was given a 1 in 4 chance, so its miss says little.

### The second direction: new inputs, tested by small nets and games
Why: inputs are the only net change that has paid in tens. Relations gave +66 to +80 at a tenth of the length and +56 at full size. Our screening method failed (29 December), so **only trained nets and games can choose**.

| Order | Input | Why this one | Doubt |
|---|---|---|---|
| 1 | **Attack through one piece:** who stands behind whom on a line (pins, discovered attacks, batteries) | places with a pin are 16% of all and carry about 22% of the damage; relations stop at the first piece | many rows change per move |
| 2 | **What defends the attacked piece:** none, one cheap defender, a defender with two duties | an enemy piece hangs at 41% of the errors | an early "en prise" input in December cost 18 to 22% speed; relations may already hold most of it |
| 3 | **King shelter and pawn breaks:** own and enemy pawns near each king, and pawns that can open lines | 60% of our points are lost with most pieces on the board (`learn-1228`); pawns change seldom, so it is cheap | our king layout may hold it. Wait for the pawn-and-king check already planned after the tune |

- **Cost each:** one small net 2.6 to 3.5 h of our card, 4,000 games at 100,000 nodes 40 min of servers. All three: 8 to 11 h of card, 2 h of games, no money.
- **Bar:** +15 with the lower end above 0. Inputs cost time: about 1.3 times a node for relations, which kept half of its +56 at 10+0.1. A pass earns a second seed and fast code, then 10+0.1, then a full net ($2.60 to $4.50).
- **Odds:** one of three useful in timed games 30%; +40 or more 4%.

## 7. What is known and what is ours

| Known | Source |
|---|---|
| Learn from the states one's own policy reaches, again after each round | [Ross, Gordon, Bagnell (DAgger)](https://arxiv.org/abs/1011.0686) |
| Weight them by what the wrong choice costs | [Ross and Bagnell (AggreVaTe)](https://arxiv.org/abs/1406.5979); [reweighting by decision regret](https://arxiv.org/abs/2211.05116) |
| Teach a chess evaluation from deep searches at **all** nodes of the tree | [Veness and others, 2009 (TreeStrap)](https://papers.nips.cc/paper/3722-bootstrapping-from-game-tree-search). The nearest relative; a hand-made linear evaluation |
| Show surprising positions more often, keep about half the weight uniform | [KataGo's methods](https://github.com/lightvector/KataGo/blob/master/docs/KataGoMethods.md): one of its larger training gains between two runs, no exact figure. It picks by the answer, for move choice, not for a value |
| Picking by high error mostly picks wrong labels and oddities | [Mindermann and others, 2022](https://arxiv.org/abs/2206.07137): harm already with 10% wrong labels |
| Training on decision cost can overfit | [robust decision-focused losses](https://arxiv.org/abs/2310.04328) |
| NNUE data is normally filtered to quiet positions | [Tan and Watkinson Medina, 2024](https://arxiv.org/abs/2412.17948), for Chinese chess, against a simple hand-made evaluation, so weak evidence here. A [Stockfish-derived trainer](https://github.com/ianfab/variant-nnue-pytorch/wiki/FAQ) skips checks and best-move captures by default |

**Ours, as far as a short search shows:** the measured damage by search decision for an NNUE; picking by a forecast from the position rather than by the error; the matched random control; the free-answer test at equal counts. I found no published trial of this combination for an NNUE. That is not proof there is none. The basic idea is **not** new.
No engine code, formulas or constants were used. While looking up our own history, `scripts/tried.py` printed three table lines of `docs/peer-analysis-2026-11-19.md`, a file I was told not to read. They named an input other engines use. It is not among the three above.

## 8. Risks, odds, cost

**What speaks against**
- **22 December:** search positions at 22% closed 10% of the gap (20% needed) and cost 3.5% on val-g19. Different now: a third of the share, tactical positions included, 5 reads instead of 12, a wider net with relations, picking by cost, games as judge. In its favour then as now: "they are mostly harder". Harder may mean **no fixed-size net can learn them**.
- **Tactical places** had no advantage at equal counts. Step 1 asks nearly the same question with a better forecast.
- **Small effects:** 22% share lowered search-place error by only 4%. If 8% lowers damage by 2%, that is about 7 Elo at 100,000 nodes, less on the clock.
- **Our own search as teacher:** level or small gains so far (+7.0 one seed; deeper finished searches 0).
- **The forecast** rests on 15,613 places of one net and two judges.
- `judge-check-1229` may find that loss a move sees only about 20 Elo. No bar here rests on it.

**Odds, with reasons**

| | Chance | Why |
|---|---|---|
| step 1 passes | 50% | 3 to 1 on paper, but tactical against quiet ended level |
| step 3 passes with two seeds, given step 1 | 35% | the earlier trial; +5 is hard to see |
| any useful gain, +5 or more in long games | **25%** | the two above (about 18%), plus R alone paying as a data change |
| +40 or more | **3%** | 80 to 90 more is shown possible by other nets, but by nets with other inputs and data as well; needs the loop to pay several times |

**Total, if every step passes**

| | servers (all eight) | our card | money |
|---|---|---|---|
| steps 0 to 2 | 4 to 5 h | under 1 h | 0 |
| step 3, second seed | 21 h | 10.6 h | 0 |
| step 4 | 9 to 10 h | 5.3 h | 0 |
| step 5 | 15 to 30 h of labels, plus the usual gates | 0, or 16 h | $2.60 to $4.50; about $3 more to rent the labels |
| **all** | **about 50 to 65 h** | **17 to 33 h** | **$0 to $8** |

By machine time about four to five days in a row, more if OpenBench keeps part of the servers. The code is extra: a collector, a forecast in the engine, a score-only setting. All small beside what exists (`src/aid.rs` on `tactical-rank-1229`, `src/poslabel.rs` on `pos-pilot-1222`). A stop at step 1 costs under half a day of machines.

**Start with** steps 0 and 1: they teach most for least.

## Sources in the project
`docs/search-bets-audit-2026-12-29.md` (experiments 1, 2, 4); branches `tactical-rank-1229`, `leap-review-1229`, `learn-1228`, `captures-net-1229`, `net-gain-1229` (raw places and judgements copied, read only), `pos-pilot-1222` 23b2a07a (`scripts/diag/pos/PLAN.md`); `docs/rented-machines-2026-12-29.md`; `docs/data-practice-2026-12-27.md`.
