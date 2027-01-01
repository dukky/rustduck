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
