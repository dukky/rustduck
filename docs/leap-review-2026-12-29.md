# Review of the thirteen leap ideas, and where to look next (29 December 2026)

An independent reading of the studies of the night to 29 December, by an agent that did none of them. Sources: plan.md, each study's branch,
raw results where a figure looked decisive, and `docs/research-2026-12-28-top-engines.md` on `learn-1228`. No games, training or new searches;
small sums on stored results are marked "computed here".

## Answer

1. **No leap was thrown away.** Eleven of the thirteen are closed rightly, at least as leaps. Two were closed further than their evidence reaches: the rule search and the team of cores.
   So was an older one: training on the positions the search evaluates (22 December).
2. **Next, in this order:** train the net on the tactical positions we leave out; train it to rank sibling moves; search for rules on the graphics card with a language
   model proposing; one shared tree for many cores. My odds of a 50 Elo leap at one thread are 8% for the best of them.
3. **Not:** a large net or transformer asked at a few important nodes.

## How to read the night's numbers

**0.01 hundredths of a point a move is roughly 5 Elo.** Three pairs agree: 8 threads lose 0.155 and 77 Elo; the deepest thread's move gains 0.029, "very roughly 14 Elo";
doubling 100k nodes gains 0.119, and a doubling is worth about 50 to 76 Elo. A rough rule, for small differences near 100k to 1M nodes. Applied to the intervals (computed here):

| Study | Positions | Half width of the interval | In Elo |
|---|---|---|---|
| Best-first, held out | 1,700 | 0.075 | ±37 |
| Free moves, held out | 1,749 | 0.09 | ±45 |
| Threads, first set | 2,349 | 0.057 | ±28 |
| Threads, second set | 7,961 | 0.033 | ±16 |
| Rule search, hand-written rules | 3,766 | about 0.05 (scaled from the rows above) | about ±25 |

So the night could see leaps, which was its purpose. It could not see gains of 10 to 20 Elo, and must not be quoted as if it had.

**Our own engine as judge.** For where to spend nodes this is acceptable: both arms share the net, and the judge searches far deeper. For the net's own
errors (briefing, memory, plans) the judge shares the blind spots under study, so those ceilings are too low by an unknown amount. Use the two outside judges of `learn-1228` for such questions from now on.

**The new net** (+56 at 100k nodes, +25 in long games) changes sizes, not verdicts. Its static error is about 15% lower, so whatever corrects or forecasts that error has less to gain.
It costs about 1.3 times the time per node, so thread figures should be measured again before they are used.

## Part 1. The closed ideas

| Idea | Verdict | Why |
|---|---|---|
| Conspiracy numbers | closed rightly | The bar was bad: a planted signal that IS the answer 70% of the time gained only 3.6 AUC points, the bar was 5. The result is clear all the same: −0.3 [−1.0, +0.6]. As a chooser of the next search it was seen on 660 tuning roots only |
| Best-first top tree | closed rightly | Perfect choice of WHERE needs 4.6% of the nodes, a perfect stop alone 6.3%: under half a doubling, about 25 to 35 Elo, with hindsight. The 1M level could not tell half from double the nodes and proves little |
| When to stop thinking | closed rightly | The best-controlled study: one clock a game, fresh games, planted gains found by the final form. −5.2 [−15.1, +4.0]. The clock tilt was found after looking, then frozen and tested afresh, which is the right way |
| Scores as a spread | closed rightly, one sentence too strong | See below |
| Search statistics correct the net | closed rightly | +0.5 points beyond what the search already has |
| The net's inner numbers steer the search | closed rightly as a leap, bar too high for a useful gain | About 30 points of error are unexplained, so the bar of 5 is a sixth of what is left, as much as the whole new net's 15%. The +1.3 found is about 4%. It belongs in the next net's head. The study's most useful finding was passed over: see candidate 1 |
| Briefing by a large net | closed rightly | The correction was fitted on half of the very same tree, better information than any net has beforehand, and still gave 2.1% |
| Hard-to-answer moves | closed rightly | Upper ends of 0.04 against a bar of 0.10 |
| Similar positions | closed rightly | Up to 379M positions, near duplicates separated, shuffled control. Even where the exact position was stored, the errors correlate only 0.42, so much of this "error" is noise of the labels |
| Free moves | closed rightly as a leap | The bar was the gain of 1.5 times the nodes, and the sample could not resolve half of it. Over all positions the perfect mild plan did help: −0.078 [−0.157, −0.004], very roughly 40 Elo, for free and perfect. Plans that can really be found: −0.007 [−0.079, +0.061] |
| Fortress solver | closed rightly | Upper end 1.44 Elo with everything recognised for free. The design was corrected during the run, in the open, with the reasons |
| Rule search | **reopen** | See below |
| Team of cores | **closed for the tested forms only** | See below |

### Threads: was the right remedy tried?

No, and most of the eight were not measured finely enough to fail. The bar was a quarter of the loss, about 0.04. On the first set that bar lies inside the intervals of stopping finished nodes [−0.063, +0.050],
reducing busy moves [−0.050, +0.081], rotating the root moves [−0.057, +0.059] and shared histories [−0.065, +0.055]. What the data do exclude, for each of these, is winning back half.

The control is sound where it matters: 8 threads and 1 thread at the same nodes. Two weak points:
- "The rest goes to less useful positions" rests on how many positions are also in the one-thread tree (16 to 34%). There is no reference: two one-thread searches with a small disturbance might overlap no more.
- Forms were tested at about 110 ms a move, 1 to 1.5M nodes in all. Eight cores matter at events with far longer thinking. The loss there is unknown.

All eight forms keep eight separate searches that meet in shared tables. The untested form is **one tree**: a node's remaining moves are shared out only after its first move is done, and helpers use that node's own bound, move count and reductions, and stop when it is cut.
It could differ because a hash table does not tell a helper why a node is being searched.

**Cheapest decisive test.** (1) About an hour on the 8-core server: eight searches of N/8 nodes, one after the other in small slices on ONE core, sharing only the hash table, against one search of N and against 8 real threads, on the 7,961 positions of the second set. If the slices lose as much as real threads,
the loss is lack of cooperation, and one tree can cure it. If they lose little, it is the price of working at the same time, and one tree will not cure much. (2) Only then, about half a night: the loss at 16M nodes in all, 4,000 positions.
**Build only if (1) shows at least half of the loss and (2) at least a third of it, 0.05, clear of zero.** Worth nothing on the one-CPU list.

### Is the limit on forecasting error size argued soundly?

Mostly. The logs of the realised errors vary by 1.57 (computed here, 33,087 leaves). A Gaussian error of KNOWN spread already varies by 1.23, a Laplace one by 1.64. So knowing the spread explains little of one realised error. The arithmetic is right, with three limits:
- It depends on the assumed shape, hence 0.29 to 0.67. Within groups of equal forecast the errors look like Laplace or heavier tails (root mean square over mean 1.4 to 1.6 in five of six groups, computed here). That fits the low end, or spreads not yet recognised; the data cannot tell which.
- It binds signals that know only the SPREAD. A signal that knows something of the error itself, above all its sign, is not bound: a second small search, or a better net. "Any forecast" should read "any forecast of the size alone".
- Correlation with a realised error is not what a rule needs. The true spread is the best possible forecast of size even at 0.5.

The closing does not rest on the limit. A degraded oracle at 0.55 needs 1.23 times the clock rule's nodes, and at 0.7 it ties. Closed.

### Rule search

The question was right and the cheap test is valuable (rank correlation with games 0.93 over the full range, 0.71 [0.34, 0.94] in the better half). The verdict says little about the idea:
- One random formula in 100,000 acts like the hidden rule, and 300 to 700 were tried: under 1% to meet it by chance. Even at a looser likeness, 1 in 2,000, it is 15 to 30%. Failure was the expected result.
- Versions two and three of the evolution were written after seeing the one before. This is reported openly and would matter only had they passed.
- "24 hand-written new rules: nothing" was the only trial of an informed proposer. At about ±25 Elo a rule it could see a disaster, not a gain of 10.
- The hidden rule of 5 to 10 Elo, the test nearest to real use, was not run.

A language model cannot be tested by rediscovery: it has read about reverse futility and would write it down at once. It must be judged by its yield of rules that are new to us. That is candidate 3.

### The previous eight positions of the same game

I would close this without a new measurement. The briefing study fitted corrections, a common shift among the forms, on half of the SAME tree and tested on the other half: 2.1% [1.7, 2.5] beyond correction history. Earlier positions of the game should know less than that.
In the spread data a leaf's error correlates only 0.15 with the mean error of the other leaves of its root (computed here). Most of the 27 to 40% is probably what correction history already uses.
If a figure is wanted: one core-hour, static errors with the tables kept from the game against cleared ones, with the eight errors added to both; reopen above 5%.

### An older verdict to reopen: training on positions the search evaluates (22 December)

- It was closed by loss (+3.5% on val-g19, limit 0.5%) and **no games were played**. The study of 72 nets found that loss predicts games poorly for changes of data and target (correlation 0.24).
- The net was 256 wide, where new demands push out old ones. Its own write-up lists the full net as not tested.
- **Tactical positions were filtered out of the extra data AND of the test.** Only 59% of the sampled positions passed "no check, best move no capture or promotion". So the kind of position where our error is largest was never tried.

## Part 2. Next avenues

At equal nodes three other nets, in OUR search, beat release 1.1 by 154 to 194 Elo at 25k nodes, and one of them by 142 at 100k. The threat net has won 56 at 100k, so very roughly 80 to 90 more are shown to be possible by a net alone, before its cost in time.
Our usual loss does not see most of this gap. Where the nets differ most: tactical positions (our error 3.5 times that on quiet ones, the gap about three times as large) and the order of positions of one game (ours right in 82.7%, theirs in 87.0 to 87.7%; our own net had chosen those positions, which flatters the others).

### 1. Teach the net the positions it is asked about, tactical ones included

- **New for us:** our data generator drops positions in check and those whose best move is a capture or promotion, and the pilot did too. The Codex review also names the missing tactical positions; here they come first, with a ceiling before any training.
- **Mechanism:** the static value steers pruning and reductions at tactical nodes too. In the learned-search study the net's inner numbers first explained 16 more points of the static error, and that was hanging captures.
  So the net seems to know, and its output does not say it, perhaps because it was never trained there. The new relation inputs should make this easier.
- **Prior work, for and against:** training on the states one's own policy visits is a known cure for shifted data ([DAgger](https://arxiv.org/abs/1011.0686), from memory, not reopened). [Tan and Watkinson Medina 2024](https://arxiv.org/abs/2412.17948) recommend the opposite for NNUE, quiet positions only. I take that as a real warning.
- **Ceiling test, 2 to 4 hours on the servers, no training:** at nodes of depth 1 to 5 replace the static value by that of a separate 500-node search, not charged: (a) at tactical nodes only; (b) at as many random quiet nodes; (c) tactical values handed to the wrong nodes. 10,000 charged nodes a move, 1,000 games each against main.
  **Go on if (a) is at least +60 and at least 30 above (b); otherwise closed.** The earlier −3 [−16, +10] for free values covered only nodes with six or more plies left.
- **Full attempt:** label about 20M such positions with 5,000 nodes (60 to 130 core-hours at the pilot's rates), one 1/10-scale pair of nets (about a night; owner's yes), 4,000 games at 100k nodes. Games decide, not loss. Bar +10, lower bound above 0. Then it joins the next full net.
- **Odds:** leap 8%, useful gain (+5 to +25) 35%.

### 2. Train the net to choose between moves, not only to guess scores

- **New for us:** our nets learn the score of single positions. Here a second term asks that among the children of one position the better move gets the better value, weighted by what the mistake costs. I found no trial of it in `tried.py` or the plan.
- **Mechanism:** a search compares siblings. An error shared by all of them costs little, a small one between near-equal moves costs the game. In our 3,766 judged positions a median of 3 moves lie within six points of the best, and the second is a median of 2 points behind (computed here).
- **Prior work:** the Bonanza method and [minimax tree optimisation](https://jair.org/index.php/jair/article/view/10871) (Hoki and Kaneko, JAIR 2014) did this for shogi; the authors report a clear gain there and only preliminary evidence for chess. I have not found it published for an NNUE; my search was short.
- **Kill test, about two hours on a few cores, no training:** take the positions of `rule-search-1228`, where every legal move is valued. Let about 12 of our own nets with known Elo at 100k nodes, and the static commands of three strong engines, value every child after its captures are resolved.
  **Bar:** the cost-weighted ordering error predicts Elo with a scatter of at most 3.6 (half of what loss achieves for data and target changes) and puts the three strong nets clearly ahead of ours. Check the values with an outside judge on 500 positions, since ours favours our own net. Passing also gives a screen for nets that takes minutes.
- **Full attempt:** 1M parents with all children at 2,000 nodes is about 60 billion nodes, one to two hours on the GTX 1080 Ti with the 1.1 net; a pairwise term in the trainer; one 1/10-scale pair; the same bar as above.
- **Against it:** the correlation of 0.15 above means shared offsets are small, so ranking and scoring may differ less than the theory suggests.
- **Odds:** leap 5%, useful gain 25%.

### 3. Rules found on the graphics card, proposed by a language model

- **New for us:** the parts have not been joined. The whole search is 342 lines that compile for the card at nearly the hand-written speed, and judged positions rank rules much as games do. 60,000 positions at 25,000 nodes are 1.5 billion nodes: **two minutes on the GTX 1080 Ti for about ±6 Elo**, where the night had ±25.
  Compile time per candidate must be measured first.
- **Mechanism:** 84 to 132 Elo of the equal-node gap is search, and about 30 hand-made attempts in one round alone did not find it. This tries hundreds, and whole changes to the program, not only formulas in one slot.
- **Prior work:** [language models evolving search code for many games](https://arxiv.org/abs/2609.33115) report gains over 15 baselines. Those are Monte Carlo searches, not a tuned alpha-beta engine, and I read the abstract only.
- **Kill test, about 4 hours of card time after a day or so of preparation:** 100 proposals written before any result and 100 random changes to the same places at equal cost; halving on 2,400, 10,000 and 60,000 positions; the best three of each on fresh positions, then 4,000 games each at 25,000 nodes.
  **Bar:** one proposal of at least +8 with its lower bound above 0, and none as good among the random ones. Otherwise closed.
- **Two conditions:** the 60,000 judged positions must be made first, and the card needs the threat net's kernel. And a language model has read other engines: a proposal must come with a reason, copy no engine's formula, and have all its numbers fitted by us. The owner should decide whether that satisfies the rule on independent development.
- **Odds:** leap 4%, useful gain 30%.

### 4. One tree for many cores

The test is in part 1. The 77 Elo lost at 8 threads is a measured quantity, not a hope. A full attempt touches the core of the search and is the largest piece of work here. Odds: 40 Elo or more at 8 threads 15%, 15 to 40 Elo 30%, on the one-CPU list zero. Do it only if events with many cores matter to the owner.

### The one not to do: a large net asked at a few important nodes

It is tempting because the card is there and transformers are strong. Our own numbers speak against each form: free values at nodes with six or more plies left −3 [−16, +10]; a perfect briefing 2.1% of the error; the policy net ordering moves, no nodes saved; quick games on the card, no sign of use.
The value of a net lies in millions of cheap answers near the leaves. As a teacher a large net is still possible, but there Leela's labels gave only +0.3 [−5.5, +6.2].

## What I am least sure of

- Whether better static values at tactical nodes are worth much: quiescence search may repair most of the damage already, and the advice to train on quiet positions only may be right. That is why the ceiling comes before any training.
- The rule of 5 Elo to 0.01 hundredths. It pools studies at different node counts.
- Of the raw data I looked at the logs of the threads and time studies, the leaf errors of the spread study, the tables of the memory study and the judged positions. For the rest I relied on the write-ups.
- The odds and the times are judgement, not measurement.
