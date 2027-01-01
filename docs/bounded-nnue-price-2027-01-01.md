# A bounded attack correction: what it could save (1 January 2027)

Step 1 of [the idea](bounded-nnue-2027-01-01.md). Branch `bounded-nnue-0101`, never to be merged. Nothing trained, timed or played.

## Verdict: park it, narrowly

The bar, fixed before the numbers: at R = 50, both rules together, at least 10% of total time for today's net, or at least 15% with inputs that cost 35% more. **Found: 9 and 14 to 15.** These are ceilings, for a certificate that never fails and a clamp that costs no strength.
Stand pat alone, which the idea wants first, gives 4 to 5.

It is close to the bar, and the verdict rests on the rule more than on a clear failure. A third place, not in the rule, would have passed (section 2).

## 1. How it was counted

- 60 positions from whole games, 30,000 and 250,000 nodes each, one thread, Hash 16. The search and its tree are today's: the scores handed up are the full ones.
- Beside the real attack sums the engine keeps 24 shadow states, one for each R and set of rules. A shadow is brought up to date only when its scheme needs the full score, with the engine's own code for choosing the start. Rows, updates and rebuilt sides are counted there. **So work put off and needed later is charged, and two rules are never counted twice.**
  A revisit of a node that had only a certificate is charged too. The shadow that settles nothing repeats the real counts (updates equal, 41 of 12.9 million rows apart, from its empty start).
- "Settled at R": the full score less R, taken through the 50-move scaling, correction history, hash bound and both cases of `improving`, still cuts. That is the average case. The cheap score can itself be up to R too low or too high; with today's net as a stand-in, 94% as many evaluations are settled at R = 50.
- Time: relations 37.3% on AVX2 ([split](attack-inputs-cheaper-2027-01-01.md)), 25.6 parts of it by rows and 13.0 by updates (they add up to 38.6, scaled to 37.3), less 2 points for the cheap head. Richer inputs are assumed to be avoidable in the same share.

Evaluations worked out at 250,000 nodes: 20% looks at a late quiet's child, 49% quiescence (65% of these stand pat), 31% where reverse futility is allowed (52% cut).

## 2. The ceiling

Percent of total time, 250,000 nodes (30,000 in brackets). "Inputs +35%" is a share of the slower engine's time.

| R, points | evaluations settled | attack work saved | **today's net** | inputs +10% | **inputs +35%** | today, stand pat only | today, futility only |
|---|---|---|---|---|---|---|---|
| 0 | 41% (44) | 40% (43) | 13.0 (13.9) | 15.5 (16.5) | 20.0 (21.3) | 6.7 | 3.4 |
| 10 | 38% (40) | 38% (40) | 12.1 (12.8) | 14.4 (15.2) | 18.7 (19.7) | 6.1 | 3.1 |
| 25 | 34% (36) | 34% (35) | 10.7 (11.2) | 12.8 (13.4) | 16.7 (17.4) | 5.3 | 2.7 |
| **50** | 29% (30) | 29% (30) | **8.8 (9.2)** | 10.7 (11.1) | **14.1 (14.6)** | 4.1 | 2.1 |
| 100 | 22% (22) | 22% (22) | 6.2 (6.3) | 7.6 (7.8) | 10.3 (10.5) | 2.6 | 1.1 |
| 200 | 14% (14) | 14% (14) | 3.3 (3.2) | 4.3 (4.2) | 6.1 (6.0) | 1.0 | 0.0 |

- Ranges over the positions (95%), R = 50: today 8.2 to 9.5 (8.5 to 10.0), +35%: 13.2 to 15.0 (13.6 to 15.7).
- **Another way to split the time:** whole games, and the 512 columns read at the activation counted as avoidable (39.1%). Then R = 50 gives 9.4 (9.7) and 14.5 (15.0, just under). Still not over, but on the line.
- Putting work off costs little: the share of work saved is about the share of evaluations settled. Without catching up, stand pat at R = 0 would save 32% of evaluations instead of 26%.
- **The looks.** Before a late quiet is searched its child is evaluated and compared with alpha. If a certificate may settle that comparison too (either way), and the child is charged when it needs the score itself, R = 50 gives **13.9 (13.5) today and 21.3 (20.8) with inputs +35%**. I added this row before seeing numbers, but it is not one of the two rules, so it does not count for the verdict.

## 3. How small could R be?

Distance between the full score and a cheap one, in points, 52,592 held-out positions (val-g19, second half; the cheap score is fitted to the full one by a line for each output bucket on the first half).

| cheap score | 50% | 80% | 95% | loss (full: 0.01791) |
|---|---|---|---|---|
| shipped net, attack sums set to 0 | 62 | 136 | 259 | 0.02953 |
| shipped net, attack sums set to their mean | 41 | 92 | 177 | 0.02271 |
| a whole net trained on pieces only (24 December, 1,536 columns) | 25 | 66 | 128 | 0.01832 |

In the search the distances are larger. Mean sums, 250,000 nodes: stand-pat cuts 60 / 143 / 316, other quiescence nodes 60 / 145 / 371, futility cuts 79 / 166 / 333, no cut there 58 / 133 / 325, looks 74 / 159 / 304.

| men | 2-8 | 9-14 | 15-20 | 21-26 | 27-32 |
|---|---|---|---|---|---|
| mean sums, search, 50 / 80 / 95% | 18 / 77 / 132 | 62 / 131 / 268 | 92 / 199 / 398 | 84 / 192 / 404 | 65 / 144 / 309 |
| pieces-only net, held-out positions | 16 / 66 / 142 | 31 / 78 / 144 | 36 / 79 / 139 | 32 / 69 / 122 | 18 / 39 / 74 |

**What a clamp destroys**, as a share of the step in loss from the cheap score to the full one (mean sums): R = 10: 84%, 25: 64%, **50: 42%**, 100: 19%, 200: 5%.

With the pieces-only net as the base the clamp seems to cost nothing from R = 25 up (the loss is even 0.00018 lower at 50). Do not read that as good news: a clamp towards a second net averages two nets, and the plain average of these two is better than either (0.01760). It does show that two good nets differ by more than 50 points in 28% of positions.
That base is also a complete second net, not a head for 2 points of time.

## 4. What is wrong or too hopeful in the note

1. **"Half of the cost" cannot be reached.** Even R = 0 saves 40 to 43%. At R = 50 the factor is 1.10, not 1.20.
2. **The radius is the price of quality.** What the attack inputs are worth lies in the large corrections, the ones a clamp cuts. R has to be small for time and large for strength; at 50 our stand-in loses 42% of the step. A net trained for it will do better, how much is unknown.
   Richer inputs, the larger prize, should need a larger R.
3. **Two points for the cheap head is a guess.** It needs its own small layers for each output bucket, and runs before the full head at the 70% of evaluations that are not settled. The pieces and the attacks are now added before the activation in one pass; that pass has to be split or done twice. Revisits add cheap passes (11% of evaluations at R = 50) unless the cheap score is stored as well.
4. **"No new inference machinery" is wrong.** Needed: a second head, a flag for each ply that the sums are missing, a place in the evaluation cache for a score that is not final, and the relations' "start from here" rule fitted again, since chains get longer. The search also takes its threat maps from the relation code; nodes that go on have them, so that part is safe.
5. **Play changes.** A settled node hands up the lower end, up to 2R under today's score. Parents store it, and correction history learns from it. The lazy test of 22 December handed up scores 79 points too low on average, and nobody has separated what that cost. Handing up the cheap score itself is as free, and nearer, but is not a bound.
6. **Correction history and hash bounds are no obstacle.** Both ends of the interval go through the same increasing steps, so the lower end stays the lower end. An exact hash score settles a node whatever R is; a lower bound helps; an upper bound pulls both ends down. But the correction is learnt from full scores, so a cheap score's own mistakes stay uncorrected.
7. **Right in the note:** no wrong skips, and never putting a partial score in the raw cache.

## 5. If someone wants to reopen it

Not proposed, by the rule. What would change the verdict is a trained cheap head at 2 points with 95% of its corrections inside 25 to 50, **and** the looks accepted as a third rule. The cheapest test of the first half: freeze the shipped net, train only a small second head on its piece columns towards the full score, and read the table of section 3 again.

## Limits

- No time was measured here. The split comes from other measurements and assumes that a row costs the same in a longer chain.
- The tree is today's. With lower ends handed up, or with a new net, it would differ.
- One set of 60 positions. Distances in the search come from one evaluation in eight.

## To repeat

`research/bounded/`: `val_sample.py` writes the held-out positions, `bounded POSITIONS NODES OUT VALFENS` is the engine's command, `an.py DIR` the tables (needs numpy). Positions: `research/attack-cheap/g60.txt` on `attack-cheap-measure-0101`. `evaldump_patch.py` adds the dump to b8b47ba6 (pieces-only net). Bench 134095 with everything off; `cargo test rel::` passes.
Check: loss of the shipped net on the sample (every tenth position) 0.018479, the trainer on the whole set 0.018481.
