# Search for new net inputs: independent review, 1 January 2027

## Part 1: blind page (written 12:32 UTC, before opening any document, branch, log or plan row on the search)

Read so far: README.md, docs/standing-rules.md, AGENTS.md, src/nnue.rs. Not fully blind: the brief told me that the
method works with gradients, curvature, split halves and a "rediscovery", and the commit titles shown to me at the start
say that pawn pairs passed on the clock (+6.2). Nothing below uses more than that.

The net: 768 piece-square inputs in 64 mirrored king/material blocks, two sides of 1024-1536 sums, a pairwise head with
8 output buckets, plus "relation" rows (attacks) added to the same sums. A new input is one more row of weights that is
added to the sums when a fact holds. So its cost on the clock is mostly *rows added and removed per evaluated position*,
plus finding which facts changed, plus cache misses on the new table. It is not the number of facts in the table.

### How I would search

**Candidates.** A grammar, not a list: atoms (piece of kind k and side c on square s; attacked / defended n times; empty;
on a ray behind; pawn structure of a file; king zone; side to move; castling and en-passant state; move counter) joined
by and / not / count / "nearest along a line", two and three atoms deep, with weight sharing as a *choice* (absolute
squares, offset only, relative to either king, file only). Sharing matters as much as the fact: the same fact at the wrong
sharing is either too rare to learn or too vague to help. Include non-binary and global facts, and facts already visible
to the net, as known-answer controls. Grow greedily from pairs to triples, but seed some triples directly: a fact
whose parts are each worth nothing (parity-like) is invisible to greedy growth.

**Price without training.** Freeze the best net. For a row of weights starting at zero the first-order effect on the loss
is its gradient g (one number per sum, averaged over positions where the fact holds); the best gain of a small step
is about half g' C^-1 g with C the curvature. Diagonal curvature is a guess and must be checked; rows that fire together
share credit, so price *families jointly* (block solve, or really fit the rows with the rest frozen) and price a new one
after the earlier ones are in. Cheaper, cleaner variant: regress the residual (target minus net output, in the loss's
own units) on the facts directly, which gives only the part a linear correction can use. What neither sees: gains that need
the head or the old rows to move too. So the price is a *ranking*, with its rank correlation to real trainings measured
on 8-10 families, including bad ones, before it is believed.

**Keep luck out.** Split by *game*, not by position: neighbours share their label. Choose on A, estimate on B, report on
a C that is touched once. The noise of a squared gradient is positive, so subtract it, or use g_A . g_B, whose mean is
zero for an empty fact. Use permuted targets (within strata of material, phase and the net's own output) and nonsense
facts with *matching frequency* as the empty distribution, and the best of millions of empty ones as the bar.
Estimate the gain of a *family* once it is chosen; single winners are always flattered.

**From loss to Elo.** (1) Real small training with and without the family, same data and steps, at least 3 seeds, and a
control of equal size and frequency filled with a useless or redundant fact, as extra rows alone may help. (2) The same at
the real width and with today's inputs: what a narrow net lacks, a wide one may already build itself. (3) Cost:
rows changed per evaluation and speed in the engine, before any long training. (4) Fixed-node games, then games on the
clock, each against the *control* net of the same recipe. Conversion loss -> Elo only from our own past pairs, with its
scatter.

### What it must pass before anyone believes a new find

1. Known answers: hide a family known to be worth Elo (attacks, or a king block) from the net; the search must find it, near
   the top, *against rivals of equal frequency and equal size*.
2. Empty facts and permuted targets give no find at the same bar.
3. The price predicts trained gain for families it has not seen, predictions committed before the trainings start, with a
   trivial rival beaten (rank by frequency; by number of weights; by material correlation).
4. Holds with a second net seed, a second data month, and the full-size net.
5. Survives material, phase, tempo and output scale being refitted first. A frequent fact can win simply by correcting
   the average or the scale.
6. Wins on the clock against an equal-recipe control, not against an old champion.

I would distrust: top finds that are frequent or stand in for material; gains that shrink by more than about half from
choosing half to confirming half; a bar moved after a look; a rediscovery in which the grammar was written by someone who
knew the answer; prices checked only on families that all work.

### Three likeliest ways to fool ourselves

1. **The little net's hunger.** Narrow, short-trained nets lack everything, so every sensible fact pays there; the full net
   already has it or cannot afford it.
2. **We find what we put in.** The candidate language holds the known winners, the tuning stops when they come out on top,
   and "rediscovery" is counted as proof that unknown things would be found.
3. **Loss is not play.** Real, tiny loss gains on quiet labelled positions, paid for with speed, and never compared with the
   same hours spent on data, recipe or a longer training.

---

# Part 2: the review (written after reading, state of 12:45 UTC)

Read: `discover-inputs-0101` (document, code, run folder on the server), `input-discovery-1229`, `cheap-inputs-0101`, the plan's rows. My checks: `research/input-search-review/` (the sieve's own output files,
and the small pieces-only net on 355,000 positions of val-g13, 2 threads on the Mac). `review.rs` belongs in `tools/nnue-trainer/src` of the search branch, where it needs `slopes` and `w1ts` public.

## Verdict: CHANGE COURSE. Let the running first round finish; do not start the second round as conditioned.

The sieve is real and a clear step beyond 29 December. But the gate to the second round is one that counting on one's fingers passes, and by its own written rule the method has already failed.

## Must be mended first

1. **By the letter of its own rule the method has failed, and the gate was changed after the results.** "Useful with limits" needs test 4; test 4 needs the planted step among the first three, and it came 7th. "Passed as a whole" also needs 1a, whose
   AUC was 0.707 against 0.75. The document reports both misses, but not what they add up to. Section 5 says the second round "starts only if the method passes"; the conditions added after 12:32 ask only for test 3 and a reviewer.
   Going on can still be right, but it must be written down as an exception with its reason, not as a pass.
2. **The blind prediction test (3) is too easy.** Its bar is a rank correlation of 0.6 with the 17 trained nets. Ranking them by *how many families of facts they contain* (0 for the heads, 5 for the bundle) gives **0.86 [0.65, 0.95]**; rows times columns gives 0.69.
   Three arms hold no new facts and four are sums of others, so most of the order is known beforehand. Honest test: the 10 single families alone (there rows times columns gives 0.13), all 17 predictions committed before anyone compares, and the method must beat these rivals.
   **Is it blind?** On the author's word only: the answers were committed at 08:27 in the very file the branch starts from. The author says so openly, and I found no sign of peeking. Somebody else should do the comparison.
3. **The rediscovery bars have no rival of equal frequency.** The sieve's ranking follows mere frequency (rank correlation 0.77 to 0.80). Without any net:

   | Ranking of the 8,720 groups | attacks in the best 100 | pawn pairs in the best 100 |
   |---|---|---|
   | sieve, pieces only | 60 | 15 |
   | sieve, with relations | 17 | 19 |
   | number of cases, neighbouring squares only | **61** | 7 |
   | number of cases alone | 12 | **13** (19 times their share; bar 3 times) |

   So the passed part of 1a and the sieve part of 2 would also be passed by a rule that has never seen a net.
4. **"The machine's 20,000 pairs equal the relations" (2.17 / 2.17 against 2.17 / 2.28%) looks better than it is.** They are **137 active facts a side** against about 20 relations. Nearly all pawn pairs (12.0 of 12.3 active) and 15 of 21 active attacks are among them. Nobody could pay for them.
   Test 1c needs a limit on active or changed rows, and a twin: the 20,000 most frequent pairs.
5. **Small fits have no zero line.** Training only the head a little longer gains 0.17 / 0.16%. Square control gets 0.08 / 0.10%, through-blocker rows 0.24 / 0.08%. Gains under about 0.2% cannot be told from "a little more training" until each has its shuffled twin; only square control has one on the list.
6. **The shuffled twin cannot catch stand-ins for material.** It takes facts from a position with as many men, not with the same material. In my sample, taking off the mean slope of the same exact material removes about 32% of the price of the best 60 groups
   (an upper limit: equal material often means the same game). Use donors with the same material and king block.
7. Small faults: (a) `slopes` in `discover.rs` leaves out the net's output bias (0.018 to 0.048 of a logit here); mostly taken off again with the mean by number of men, one line to mend. (b) The head of the file says that in `pick` half 1 chooses and half 2 judges;
   the code chooses and reports the product of both. On shuffled facts such choosing gives 7% of the real sum, so the effect is small, but the text is wrong.

## What I checked and found sound

- **Slopes:** against central differences of the net itself, 1,775 positions: cosine 0.998, length 0.999. My loss on V is 0.024027 (theirs 0.024049); the ridge, from other positions, 1.08e-3 against 1.11e-3.
- **One curvature for all facts:** I expected this to favour facts of sharp positions. It does not: groups differ from the mean by 0.83 to 1.20 (5 to 95%), and correcting for it changes the best 100 by 2 or 3.
- **Halves by game; gain as a product of halves; held-out sets free of training positions:** right. Repeated openings can still sit in both halves of the sieve.
- **The best evidence is not in the document.** Price of each family in the three nets (sum over groups):

  | | pieces only | + relations | + pawn pairs |
  |---|---|---|---|
  | attacks | 3.56e-3 | 0.87e-3 (**-76%**) | 0.84e-3 |
  | pawn pairs | 6.3e-4 | 5.4e-4 (-14%) | 1.8e-4 (**-66%**) |
  | through one man | 6.4e-4 | 3.6e-4 | 3.6e-4 |
  | all others | 6.6e-3 | 4.3e-3 | 4.1e-3 (-6%) |

  The price of a family falls sharply when the net is given just that family. Frequency cannot do that, and the attempt of 29 December failed exactly here. Two warnings: a quarter to a third of the price remains for facts the net already has, so that is the floor for news;
  and through one man, none in the best 100, has two thirds of the pawn pairs' sum, much as in games (+9.2 and +16.1). **Sums over families tell more than the best 100.**
- Attacks also beat other groups of like frequency with as many pawns, 82% of the time (68% once relations are in).

## What only looks shown

- **Sizes.** The joint choice promises 5.0e-3 a case, which is 1.0e-2 a position or about 37% of the loss; the fit found 2.2%. In my sample the strongest rows earned about half of the formula's promise or less, and most others lost on unseen positions (355,000 positions are few for 128 numbers a row).
  The sieve ranks; it does not price. Its numbers must not be turned into Elo.
- **Were the bars set before results?** Their text was not changed after 08:44:32 and changes are logged (shuffled control first 23%, then the method changed; 12 to 30 million positions). One trial output of the sieve is dated 08:43:46, 46 seconds before the commit.
  I cannot tell whether it was looked at; "before any result" should read "before any result was read", if so.
- **Blind page's first trap, "the small net's hunger", is real here:** pawn pairs 1.51% at 128 columns and 0.74% at full size; file facts 1.12, 0.80, 0.76%; destination masks 7% and 0.00%.

## Breadth

Missing by construction: facts of three or more men (pins and batteries only as pairs), the same fact shared over squares, counts, king zones, castling and clock, anything entering the small layers, any fact that pays only if old rows move too, and pairs that are worth nothing apart (round two grows only from the best pairs).
The labels are also ours: what is neither attack nor pawn pair is called "other" and not looked at, though it is 64 to 73 of the best 100 and the whole point of the search.

**Best next widening:** not more millions of facts, but (1) search **on the net that has pawn pairs**, as the next full net will; (2) pairs shared over squares (family 1b), cheap to hold in cache; (3) rank by price per row changed; (4) triples by step (3b), with through-blocker facts hidden as the test. Learned terms: leave out, already tried.

**One lead is there already.** With relations and pawn pairs in, the two best groups are a *bishop straight in front of an enemy pawn*, from both sides; the knight's are 7th and 9th. All eight such groups: 0.32 active facts a side, a sixth of the pawn pairs' price in the net without them.
By that share about +3 at equal nodes at best, less its cost, so small; but it is the first find that is neither attack nor pawn pair, very cheap, and a fine trial of the whole road. It was found by looking at the top of a list and needs its own confirmation.

## The way to Elo: cheapest honest test of a find

1. Rows of zeros in the engine: time a node (an hour). Over half of the hoped-for Elo: stop.
2. Fit on the **wide** net with pawn pairs, against a twin with the same material and as many active rows, two seeds, H and V.
3. One 1/10-scale net on the card against the control **with pawn pairs**, 4,000 games at 100k nodes, then on the clock. Nothing goes from a 128-column net straight to Elo.

## Use of time

The first 14 hours on one small server are cheap and the remaining jobs answer real questions; the wide net comes before the second opinion, rightly. Twelve more hours are worth it only after points 1 to 5 (about an hour of work, mostly on files that exist).
If the single families come out no better than the rivals, stop. Against known alternatives (pawn pairs, already passed at +6.2 on the clock, and through-blocker rows), this is a side bet and should cost no card time yet.

**My odds (guesses):** an input not already on our list, worth 3 Elo or more on the clock: **8%**. Something worth a 1/10-scale arm: 30%.

---

# Part 3: predictions against trained nets (1 January, 15:10 UTC)

**Can't tell whether the method beats simple rivals.** By the author's rule (a higher rank correlation than each rival on the ten) it is not closed; nothing is shown on the seven families that were blind.

Order of events: judging column fixed in 28788b17 (08:44), rivals and rule in 77c26591 (12:48), raw fits in 33006ee5 (13:49), predictions in 13ab11cb (15:07), comparison after that (`compare.py`). Truth: stage 1 of `cheap-inputs-0101`, 128 columns, 100 million positions, committed 08:27.
**The truth has no controls of its own:** each arm is compared with its base net, one seed, no shuffled twin at 128 columns.

| Rank correlation with the gain on H (chance of as much by luck, one-sided) | ten | seven blind |
|---|---|---|
| method, `B_raw_H` | **+0.75** (0.009), bootstrap 0.12 to 0.99 | **+0.25** (0.30), bootstrap -0.67 to 0.83 |
| active facts | +0.28 (0.22) | -0.18 |
| rows | +0.12 (0.38) | -0.58 |
| rows times columns | +0.22 (0.26) | -0.58 |

On V: method 0.74 and 0.25. Method less best rival (active facts), ten: [-0.58, +1.33]. Without relations, which start from another net: 0.65 on nine. Less the twin: 0.55 on ten, -0.11 on seven.
The three known families are ranked 1, 2, 3, rightly, and carry the result. Shaking the truth by 0.1 point, as one seed might, moves the seven between -0.21 and +0.54.

**Related positions:** yes, the fits suffer. They read whole games, every position (stride 1), 30 million; the twin of the relations loses 0.70%, which is learning by heart. The truth nets read the same files the same way, so agreement between the two cannot show this fault. The sieve takes one position in eight and is affected less.
