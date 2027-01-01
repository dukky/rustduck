# A method that finds useful net inputs by itself (1 January 2027)

## Answer (19:00 UTC)

**Not passed, and by my own last rule closed as a method that decides.** It missed five of its bars, among them the new test of sensitivity (6 and 7 of 12 plants, bar 9), and its blind predictions are "can't tell" (+0.75 on ten families, +0.25 on the seven that were blind).
**One part is worth keeping: the sieve.** In ten minutes on four threads it puts a price on some 250,000 facts at once; without being told any chess it puts attacks first on a pieces-only net and pawn pairs first once attacks are in. It can suggest and sort; it cannot promise a gain.
It found nothing new that is proven. Section 7 has the results against the bars, what may be claimed, and four kinds of fact beyond pairs of men for the plan.

## 1. My own list of methods, written before reading the earlier attempts

Notation: a trained net gives y(p); its loss against the TRAINING target has slope r(p) and curvature h(p) in y.
J(p) is the slope of y with respect to the accumulator (one vector for each point of view). A candidate row x is a yes/no fact.

- **A. Price a zero row (coordinator's idea).** G_x = sum of r(p) J(p) over the positions where x holds. With the shared
  curvature C = mean of h J J' (one matrix, not one for each row), the predicted drop in loss is G' C^-1 G / (2 n). Noise:
  the product of two independent halves (G1' C^-1 G2), whose expected value is zero for a useless row.
- **B. Solve sets, not rows.** Rows overlap, so a sum of single prices is too high. Take a set (a family, or the best K
  rows) and fit its rows together against the frozen net with the slopes J held fixed. This is a plain linear problem;
  a few million positions of stochastic descent solve it, and the drop is read on OTHER positions. Price for a set = that drop.
- **C. Let the net choose.** Train one net on hashed "all pairs", with a penalty for each row in use; the survivors are
  the discovery. About 500 pairs hold in a position, so this costs some 30 times a normal net: only as a last step on a shortlist.
- **D. Grow from pairs to triples.** For the best pairs, split their positions by each third fact (another man, an empty
  square) and price the split: a third fact that changes G is worth a row of its own.
- **E. Kernel solve.** Family gain from ridge regression with kernel (shared facts) x (J.J). Exact, but limited to some
  50,000 positions; the number of judged positions was the weakness last time, so not first choice.
- **F. What the existing inputs already explain.** At a trained optimum G is zero for every existing row, so a candidate
  that only repeats them scores zero by itself. The curvature must be reduced though: a row that is nine tenths
  explained by the base has only a tenth of its positions' variance left to use.

Choice before reading: A as the wide sieve, B as the judge of sets, D to grow, all with the training target. Expected weak
point: the frozen net. New inputs also change what the OLD weights learn, and first-order prices cannot see that.

## 2. After reading the earlier attempts

- `input-discovery-1229` used method A's slopes too (64 directions) but judged positions, and ridge for families. It was short of positions by a factor of 100 or more, and its errors were those
  against deep searches. `bet-destinations-1231` showed that a readout on the frozen net's OUTPUT is blind, and that training the small layers on sees far more. Rows on the accumulator lie between the two: they
  multiply with the columns as they are, but the columns do not move. Whether that is enough is what tests 1 to 3 ask.
- Halves are split by game (whole chunks), not by position: the label holds the game's result, which neighbours in a game share, and a rare fact that lives through one game would otherwise look good in both halves.

## 3. The method, fixed before any result (1 January, 08:44 UTC)

**Facts.** No chess in them but the board: every pair of men (own or enemy, kind, square), split by what stands between them (nothing or no line, one man, more): 883,584 facts, seen from each side as the net sees them.
Then man and empty square by who attacks it, and triples grown from the best pairs.
**Sieve (A).** `nnue-trainer sieve`: u = M^-1/2 J, M the mean of c J J' plus 0.3 of its mean eigenvalue; gain of a row = 2 G1.G2 / n over two halves of the games. Two versions of n: plain, and what is left of the cases once
the net's own rows for the two men are taken out (**used for ranking**). Positions: one in four to one in sixteen of whole files, 20 million or more.
**Groups.** Facts with the same two men, the same step between them (files without sign, ranks with sign, seen from the own side) and the same class are one group; the sum of their gains ranks it. This too needs no chess.
**Sets (B).** `train --only new` from the base net: the new rows start at zero and alone are trained, 12 million positions, rate 1e-3 to 1e-5, same data, order and seed for all. Gain = loss taken off the held-out set H, at the best scale.
For heads: the base's heads copied twice, `--only head`, less the same for the undivided heads. **B2**, second opinion: the same start, all weights training, less the base trained on in the same way.
**Choice (pick).** From the best 8,000 facts, one after the other by what each adds to those already chosen (Cholesky on how often they hold together).

**Labels for judging only.** A group is an *attack* if one of its men attacks or guards the other on an open line; *through one man* if that is so behind one man; *pawn pair* if both are pawns on the same or neighbouring files.

| Test | Passed if |
|---|---|
| 1a. Pieces-only net, sieve | of the 100 best groups at least half are attacks, and at least three times their share among all groups (groups with 5,000 cases or more); and within the same two men, gain a case puts attacks above other steps with a probability (AUC) of 0.75 or more, mean over the kinds of attacker |
| 1b. Pieces-only net, sets | relations first, before pawn pairs, through one man, square control and the other families; order of relations, pawn pairs, through one man as played |
| 1c. Chosen by the machine | pieces plus the machine's choice of at most 20,000 pairs, trained from nothing (128 columns, 100 million), gains at least 70% of what the 75,040 relation rows gain |
| 2. Net with relations | pawn pairs (B) before square control, second heads, king, mobility and loose pieces; and pawn pairs hold at least three times their share among the 100 best groups of the sieve |
| 3. Calibration, blind | rank correlation of B with the 17 trained nets at least 0.6, lower end of its 95% range (bootstrap over arms) above 0.2; and relations > pawn pairs > through one man |
| 4. Controls | facts of another position with as many men: sum of gains under 5% of the real one, and no group of them among the best 1,000; a planted step (own knight, enemy bishop three files and one rank on; 0.05 of a logit) comes among the first three groups of its two men, and B finds at least half of what the same rows gain when fitted against the truth |
| 5. Wide net | reported: the same families on the 1/10-scale control (1,024 columns, relations) and whether their order changes. Trusted for proposals only where small and wide agree, or the wide one alone says yes |

**Passed as a whole:** 1a, 1b or 1c, 2 and 4, and 3 at 0.6. **Useful with limits:** 4 and at least two of the others; it is then said for what. **Failed:** anything less.
A proposal must show a gain in B on the wide net above its shuffled twin with the lower end above zero, and is given with rows, changes a move and cost; at most three.

I have not read stage 1 of `cheap-inputs` (its table stands in the file of my branch; I stopped at the line above it), nor the results of its order check.

## 4. Log

- **08:51 UTC, changes while the tool was tried out** on two files (4.6 million positions) on the laptop; the bars stay. What was seen: the sieve's best groups on the pieces-only net (pawn and minor piece a pawn's
  capture apart, rammed pawns, chains, phalanxes), its shuffled control, and that the net with relations has 4.2% less loss on H than the pieces-only one (needed to check the fit; so this one gain is no longer blind).
  1. **The shuffled control failed: 23% of the real sum, bar 5%.** All of it lay in facts that hold very often: the net's mean slope on this data (by number of men and side) was credited to any common fact. That mean is now
     taken off every fact, for each half by itself. Shuffled then 2.9%, and its best groups hold no more attacks than chance. The ranking hardly moved.
  2. **The set fit (B) went backwards with 3 million positions** (relations +1.4% loss, pawn pairs +0.2%): rare rows are mostly noise then. 30 million instead of 12, fixed before any fit with more than 3 million.
  3. The planted step gained five times its own real value (rank 26 to 8 of 79 steps of these two men) but did not reach the first three: knight and bishop that attack each other are worth four times more. 0.05 of a logit in 0.7% of cases is a small plant. The bar stays;
     a plant of 0.15 is run beside it, to tell a blind method from a small plant.
- All of this was development. The verdict comes from runs on all fourteen files on the server.
- **10:25 UTC, sieve on all fourteen files** (24 million positions each, 9 minutes on 4 threads; no fit has been seen yet). Small nets, 249,345 facts seen 200 times or more, 8,720 groups with 5,000 cases:

| | Pieces only | With relations |
|---|---|---|
| attacks: share of all groups / of the best 100 | 0.118 / **0.60** (5.1x) | 0.118 / 0.17 (1.4x) |
| pawn pairs, neighbouring files | 0.007 / 0.15 (22x) | 0.007 / **0.19** (28x) |
| through one man | 0.090 / 0.00 | 0.090 / 0.00 |
| AUC, attack against other steps of the same two men | 0.707 (bar 0.75) | 0.587 |
| shuffled facts, sum against the real one | 2.1% | 1.9% |
| best shuffled group would rank | 1,552nd | 2,653rd |

  Pieces only, best ten: rammed or doubled pawns, pawn and knight, bishop or pawn that attack each other, pawns that guard each other. With relations the **six best groups are all pawn pairs**: doubled, side by side, rammed, one file and two ranks apart.
  **1a: two parts passed, the third (AUC) missed.** 2, sieve part: passed.
  Planted step, 0.05 of a logit: 25th of 118 steps before, **7th after (bar: first three): missed by the letter**. Its rise is ten times that of any other step, and with 0.15 it is first. The sieve sees it; the bar forgot that real steps are worth more than that plant.
- **12:32 UTC.** First fits (30 million, frozen net, H / V): relations 2.17 / 2.28%, **the machine's 20,000 pairs 2.17 / 2.17%**, pawn pairs on pieces only 0.96 / 1.10%, pawn pairs on relations 0.53 / 0.76%. Trained from nothing: still to come (that is the bar of 1c).
  Order of the jobs changed for time: wide net before the second opinion (B2).

## 5. A wider second round (asked for by the coordinator for the owner, 12:30 UTC; starts only if the method passes, with bars written first)

One fact updated costs about 45 ns of one thread; today's pairs are some 550 a position, 40,000 positions a second. A row takes 1.3 KB (128 directions, two halves, offsets); the server holds about 4 million rows.

| Family | Candidates | One pass of 24 million | Remarks |
|---|---|---|---|
| 3a. Triples grown from the 1,000 to 3,000 best pairs, third a man or an empty square | 0.8 to 2.5 million | 15 to 40 min, 1 to 3.3 GB | built (`--space 4`), not yet run |
| 3b. All triples, as steps without squares, within a window of 5 by 5, and all men met first, second and third on a line | about 1 million | 20 min, 1.3 GB | sees triples whose pairs are weak. All triples by square are 75 million: too many. **Rediscovery test: through-blocker facts** |
| 2. Other atoms (square attacked by a kind, attackers 0, 1, 2+, first and second man on a line, file without pawns, distance to kings, material) crossed with a man on a square | 0.5 to 1 million | 30 min | castling rights are not in the records; they can be inferred only in part |
| 1b. Pairs without squares | 10,000 to 30,000 | 10 min | the groups of today, but with one shared row each |
| 4. Facts of the path (last move, last capture) | 0.1 million | 10 min | only where the record before is the ply before; clock and hash entry are not in the data. Kept apart: they spoil hash and evaluation cache |
| 5. Learned terms over bitboards | 10,000 tried a round | 30 min a round | needs the gates of `bet-bitboards-1231` |

Guards: halves split by game, a shuffled twin of every family in the same pass size, confirmation by B on H and V, and the rank by gain for each row changed by a move. For each proposal: whether public prose already describes it.
- **Second round, conditions (coordinator, after 12:32 UTC):** 12 more hours on the server, straight after the first 14, **if** (1) the blind prediction (test 3) reaches its bar and (2) an independent reviewer finds nothing that must be mended first.
  Order: pairs without squares, other atoms, triples with the through-blocker test, learned terms last; path facts only as last move and last capture. Missed parts of the bars are reported as missed.

## 6. After the independent review (`input-search-review-0101`, a1f91124): CHANGE COURSE

**By the letter of section 3 the method has not passed.** Test 4 asked for the planted step among the first three; it came 7th. Test 1a asked for an AUC of 0.75; it is 0.707. "Passed as a whole" needs both, and "useful with limits" needs test 4:
so what section 3 calls *failed* applies. The second round was to start only after a pass; the 12 hours granted on easier conditions (section 4, last point) are withdrawn. Anything done beyond this point is an exception, for the reasons and under the bars below, and not a pass.

**What I have seen of stage 1, and when.** Relations +4.2% (08:50, my own check of the fit, both nets on H). Then, on reading the review, in a line that my masking of numbers missed: **pawn pairs +1.51% and file facts +1.12% at 128 columns**, and masks by destination 7%.
So three of the ten single families (relations, pawn pairs, `files-M`) are not blind for me. The other seven are. The predictions are the output of a job that was queued at 09:21, with the measure fixed at 08:44 (B, gain on H), and I change neither. The comparison is done by the reviewer, not by me.

### Rules for the repair, written before any of it was run

**Predictions.** For all arms: B (gain on H, in % of the base's loss), raw, as fixed in section 3. Beside it, as second and third column: B less the head's own retraining, and B less the family's twin. Judged on the **ten single families**: relations, pawn pairs, through-blocker rows, `files-M`, `files-L`, `files-S`, `king-L`, `mob-L`, `loose-L`, `ctrl-L`.
Rivals, committed in the same file: active facts a side, rows, rows times columns. The method must have a higher rank correlation with the trained gains than every rival, on the ten; also shown on the seven that were blind. If it does not: **closed**.

**New test of sensitivity.** Why the old plant was too weak: the price rises with the square of the size. The plant's root price went from 1.32 to 2.82 (in 0.001), that is 1.51 for 0.05 of a logit; the third real step of knight and bishop stands at 4.1, so nothing under **0.093** could have come among the first three, however good the sieve. The bar was impossible, not merely missed.
New: twelve plants at once, drawn by a random generator (seed 20270101) among the steps of an own and an enemy man that are no attacks, are not in line through one man, and have 50,000 cases or more; each 0.10 of a logit, signs drawn too; on positions of games that no sieve has used. Each is looked up among the steps of its two men, on the pieces-only net and on the net with pawn pairs.
**Bar: at least 9 of 12 among the first three on both nets, and at most 2 of 12 in the same run without plants.** Missed: closed.

**Rivals of equal frequency.** On the same fresh positions: groups in 20 equal classes by cases; of the best 2% by price in each class at least 35% are attacks on the pieces-only net (their share is 12%; frequency alone gives 12% by construction).
And a test that frequency cannot pass, on a net I have not looked at with the sieve: on the trained net with **through-blocker rows**, the price of facts through one man must be at least 50% lower than on the net with relations, and that of pawn pairs and of the rest must fall by less than half as much.
(The review found the like for relations, -76%, and pawn pairs, -66%; those are known now and prove nothing new by being repeated.)

**Equal active facts.** Relations have about 20 active facts a side. The machine's set again, by price for each case until 20 facts a side are active, at most 75,040 rows; its rival: the most frequent pairs with as many active. Bar, trained from nothing: at least 70% of the gain of the relations, and above its rival. The 20,000 pairs of 12:32 had **137 active a side** and held nearly all pawn pairs: that they equal the relations says nothing about a net one could pay for.

**Zero lines.** Every family gets a twin: the same facts from a position of another game with the same material and king blocks (then the same material, then as many men; positions that share most squares are refused). A gain counts only beyond its twin.
**Code:** the output bias was missing in the slopes (0.018 to 0.048 of a logit); the head of `discover.rs` described `pick` wrongly.

### Log of the repair

- **15:07 UTC: predictions committed** (`research/discover-inputs/results/predictions.tsv`), all 18 arms, before any comparison. Column to judge by: `B_raw_H` for rows; for the three arms with other heads `B_less_head_H`, as section 3 said. Ten single families are marked 1.
  Rivals in the same file: `active`, `rows`, `rows_x_columns`. The other columns (V, less the head's own retraining, less the twin) are second views, not choices to be made afterwards. Relations start from the pieces-only net, all others from the net with relations.
- Twins mostly sit at zero or just below it (-0.07 to +0.02%), those of the many-row families lower: relations -0.70%, through-blocker rows -0.16%. So thousands of useless rows cost loss in a fit of 30 million positions, and the raw gain of such families is understated, not flattered.
  `files-S` is not above its twin by more than 0.05%; square control 0.08%, mobility 0.07%: nearly nothing.
- The second opinion (B2, all weights training) was not run, for time. The plants were drawn with at most one step for each two men, which section 6 did not say.

## 7. Closing (1 January, 19:00 UTC)

### Results against the bars

| Test | Result | |
|---|---|---|
| 1a attacks in the best 100 groups, pieces only | 60%, 5.1 times their share | met; but frequency among neighbouring squares gives 61 (review) |
| 1a AUC within the same two men | 0.707, bar 0.75 | **missed** |
| 1b families' order by sets | relations 2.17%, all others under 1% and from another base; pawn pairs 0.53%, through one man 0.24% | in the order played |
| 1c 20,000 pairs trained from nothing | not run: 137 active facts a side, no fair comparison | open |
| 2 pawn pairs on the net with relations | the six best groups; 0.53% against 0.39% and less for every other single family | met |
| 3 blind prediction | ten families +0.75 [0.12, 0.99], rivals at most +0.28; seven blind ones +0.25 [-0.67, 0.83] (compared by the reviewer) | **can't tell** |
| 4 shuffled facts | 2.1 and 1.9% of the real sum (23% before the repair of 08:51); none in the best 1,000 | met |
| 4 planted step, 0.05 | 7th, bar first three | **missed** |
| new: twelve plants of 0.10, unused games | 6 of 12 (pieces only), 7 of 12 (with pawn pairs) among the first three, bar 9; without plants 0 and 1 | **missed: closed by the rule of section 6** |
| new: equal frequency | 67% of the best 2% in 20 classes of equal frequency are attacks, bar 35% (share 12%) | met |
| new: net given through-blocker rows | price of facts through one man -41%, bar -50%; pawn pairs -10%, attacks -15%, rest -12% | **missed**, in the right direction |
| new: set with a limit on active facts, from nothing | 60% (H) and 66% (V) of the relations' gain, bar 70%; the most frequent pairs 0 | **missed** |
| 5 wide net | sieve only, no fits | partly done |

- **Plants:** all twelve rose on both nets, mostly by far (35th to 1st, 71st to 2nd), and five or six did not reach the first three. The sieve sees a planted fact, but not reliably as one of the best.
- **Set with a limit:** it stopped at the limit of 75,040 rows with only **2.8** facts active a side, not the 20 meant, as price for each case prefers rare facts. So it is not the comparison at equal activity that was asked for. That 2.8 active facts give 2.5% (H) where the relations' 20 give 4.2% is the more interesting reading; one seed, and nobody has counted how often these rows change.

### What may be claimed, and what not

- **Yes:** the sieve sees more than frequency; the price of a family falls when the net is given that family (relations -76% and pawn pairs -66% in the review's table, through one man -41% here, on the wide net pawn pairs -48% while the rest lose 12%).
- **No:** that a price or a frozen fit foretells the gain of a trained net; any Elo; that the best of a list is a find. The sieve promises two or more times what a fit keeps.
- **Why it fell short, as far as I can see:** (1) the truth itself is weak, one seed at 128 columns; (2) the fits read whole games and learn by heart: useless rows in the relations' number cost 0.70%; (3) the old weights cannot move: relations give 2.2% frozen and 4.2% trained.
- **Small nets mislead about order.** With relations and pawn pairs in, the ranks of small and wide net agree at 0.28 for pairs of men (34 of the best 100 in common, chance 1) and 0.59 for man and empty square (45 in common, chance 2). Sieve the wide net, not the small one.
- **The review's lead** (bishop or knight straight in front of an enemy pawn): confirmed on unused games on the small net (ranks 1 to 4 of 8,524 groups), much weaker on the wide one (ranks 46 to 344 of 8,493). It is a pair of men and belongs to the search inside training.

### Candidates for the plan: kinds of fact beyond pairs of men

All on nets that have relations. Price in the sieve for each active fact on the wide net that also has pawn pairs, in 1e-6; the yardstick is **3.7 for attacks, which that net already has**. Fits: small net, frozen, H, 95%, without pawn pairs unless said. Changed rows were not measured; the plan ranks by them, so they come first if one is taken up.

| | Kind | Evidence | Active a side | Rows |
|---|---|---|---|---|
| 1 | **Three men on a line** (slider, one man, the man behind) | Sieve, wide net: **11.1**, highest of all kinds; pawn pairs do not lower it (small 3.4e-4 to 3.6e-4, wide 7.1e-5 to 6.8e-5). Games at 1/10 scale: +9.2. In work already | 6.1 | 55,296 |
| 2 | **Files:** passed, isolated, doubled, no pawn, blocked pair | Fit: +0.39 [0.32, 0.45], twin 0.00; **on top of pawn pairs still +0.32** (0.85 against 0.53). Never seen by the sieve. In work already (`cheap-inputs-0101`) | 11.3 | 72 |
| 3 | **Loose pieces** (attacked and not covered, or attacked by a lesser one), counted by kind | Fit: +0.26 [0.24, 0.29], twin 0.00. By far the most for each active fact. No sieve, no wide net | **0.4** | 60 |
| 4 | **Squares round the king** by who attacks them, safe checks, open lines | Fit: +0.33 [0.30, 0.37], twin 0.00. Sieve, wide net: 4.6, hardly above the yardstick | 6.6 | 76 |

- Lately reported by the coordinator, not by me: 3, 4 and mobility together gained 2.0 to 2.2% over a net with pawn pairs and files (one seed, no control yet). That would be the best evidence for 3 and 4; its control decides.
- **Just below the list:** the empty square in front of a pawn by who attacks it. First of all man-and-empty-square kinds on both nets, 5.7 on the wide one against 3.7; 6.6 active. Sieve only, no fit.
- **Left out:** mobility alone (fit +0.07 beyond its twin), square control by square (+0.08, 49 active), castling rights, counts of men, facts of the path: no evidence from me either way.
- **None of these is new.** All are old terms of hand-written evaluations or are known as net inputs in public prose. That is from general knowledge: I made no search for it today. The idea of ranking features by the slope at zero is known too (grafting, score tests); I know of no public use on a chess net, and did not search.

### Keep
`sieve`, `found.rs` and the ids of facts (unchanged, as others build on them), twins by material and king blocks (`--twin`), `--only new`. How to run: `research/discover-inputs/sieves.sh`; to read: `groups.py`, `kinds.py`, `rank.py`.
