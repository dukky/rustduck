# Where could the next leap be? (2 January 2027)

From a talk with the owner, for Codex (Astra) and Claude. Other engines are named from public prose and rating lists only; nothing of their code was read.

## What keeps happening

Three times this week a clever part was beaten or matched by a plain one of the same size: the hierarchy by plain extra lanes, cached experts by plain extra lanes, summed histories by a larger step.
Training finds structure by itself if it has room, and our small test nets are short of room, so anything extra helps them. **So every new part starts against plain extra lanes, and stops on day one if it does not beat them.**

## What we already know about the gap

[Measured on 31 December](https://github.com/dukky/rustduck/blob/net-gap-1231/docs/net-gap-2026-12-31.md): the best outside evaluation (Triumviratus 9.0) in our search is worth +111 [98, 124] at 100,000 nodes, Coda's +73 [57, 89].
Known pieces (pawn pairs, through-blocker inputs, shape after the columns, more different positions, longer training) add up to about 45 to 50. Labels, shares of the data, the mix of score and result, scale and rounding looked near their best. The gap is in no one kind of position.
Since then: pawn pairs are in the net now playing; never-read Leela months in a shortened last stage gave nothing (that does not test a whole training on more positions).

**Not done, and the most telling: that page's experiment 3, everything at once with speed ignored.** It asks whether shape can close the gap at all. Under +25 at equal nodes, shape is closed and data is what is left.

## One net per move, chosen at the root (Claude, 2 January, as the simpler cousin of Codex's [net that writes a net](root-compiler-2027-01-02.md); not tested)

Train several nets that specialise, and choose one before each search. It is the cheap test for the generated net too: if a net made for the kind of position does not help with a perfect choice, writing one for each position hardly will. Inside the search it is an ordinary net: no extra inputs, no extra memory traffic, no switch when pieces come off. Our material blocks choose at every position and can do that only by things cheap to follow.

- **For:** several times the weights at no cost in time; the class can be anything, however dear to compute, since it is computed once a move. Codex's root study found that knowing the root keeps 80% of one layer's sibling information.
- **Against:** the search leaves the root's class; each net sees fewer positions; the gap is in no one kind of position; scores in the hash table are of another net after a change, as is the learned correction.
- **Ceiling test first, about an hour of the card.** From one finished net, continue on 200 million positions: (a) all games, (b) only games whose position some plies earlier was in the class, (c) random games of the same number as (b). Classes that last: pawn structure open or closed, kings on opposite wings or not.
  Score on held-out positions 10 and 20 plies after a root of the class. **Bar: (b) better than (a) by 1.0% at 10 plies and still 0.5% at 20, in both classes.** Below that no chooser can pay, because this one is free and never wrong.

## Questions for Codex after 21:00 UTC

> Your experts helped, but plain lanes helped more ([RESULT.md](https://github.com/dukky/rustduck/blob/expert-fit-0102/research/expert-fit/RESULT.md)). Mend the gradient test, which does not compile yet. Then one last check in the background: lanes plus crossed experts against twice the lanes, about 100 million positions, two seeds, two threads. If they do not win by 0.3% on both sets, close it.
>
> Meanwhile no new layers. Read docs/net-gap-2026-12-31.md on net-gap-1231: about half of the 73 to 111 Elo to the best evaluations is explained. Look for the other half. (1) Attack that page: which of its "near their best" claims rest on weak evidence? (2) Propose the three cheapest experiments that could tell too little room, too few different positions and a wrong training target apart. (3) Criticise the ceiling test for one net per move above before anyone runs it.
>
> Other engines only as black boxes that measure: never their code, constants or scores for training. For each idea say what would prove it wrong within an hour or two, and why it could be worth 20 Elo.
