# What can Rustduck learn from our Monte Carlo engine? (30 December 2026)

Branch `mcts-lessons-1230`, never to be merged (research code in `src/second/`, off by default, bench 109426 as main). The Monte Carlo engine is ours
(`dukky/engine-learning`, branch `mcts-1230`); question numbers are those of its `experiments/t80-bootstrap/MATCHES.md`.

## Rules, written before any of the three tests was run (30 December, 21:18 UTC)

Already answered by earlier tests and not repeated: the policy net for ordering, for sparing late quiets, at the root (22, 23 and 26 December); the Monte Carlo engine as a second opinion on
300 positions (26 December); spread and uncertainty (28 December); better order for checks (23 December). Three leads had no test:

**A. The correction net, free.** K186 (512 wide, trained on what a Rustduck net gets wrong) mixed into every evaluation of Rustduck as the Monte Carlo engine mixes it: expected score `(1 - w) tanh(cp / 297) + w v`,
then back to centipawns, times one constant that keeps the mean size of the evaluation (from 1,500 stored positions, no search: 1.405 for w = 0.35, 1.233 for 0.20, 1.020 for the control). Its time is not counted.
25,000 nodes a move, UHO openings, both colours, against the same binary with the mix off, 2,000 games an arm:
- `K35` w = 0.35, as in the Monte Carlo engine; `K20` w = 0.20.
- `P35`, control: Rustduck's own net before the threat net (weaker by 56 Elo) at w = 0.35. It says what *any* second net gives by averaging errors.
- **Alive** if the better K arm has its lower end at +20 or more. Reason: the net can never run beside ours (it costs more than a node), it could only be folded in by training; with a third of a gain surviving
  training (a guess) and 0.7 from fixed nodes to the clock (measured over ten cases), +20 becomes about +5. **Special** (the correction, not just averaging) only if K beats P35 with the interval of the difference above zero.
- If P35 alone reaches +20: the finding is "average several nets as teacher", not a lead from the Monte Carlo engine. Below: closed.

**B. Which positions does the Monte Carlo engine understand better?** The 4,250 positions of `judge-check-1229` (whole games, four a game), where the moves of main and of 43 other builds at 100,000 nodes are already
judged. Our Monte Carlo engine (settings and nets of question 57) gets the time main needs for 100,000 nodes, both measured four at a time on the same server. Judges as there: A = main at 1M nodes after the move, S = Stockfish 19 at 300,000, a black box.
- **Ideal chooser**, without the luck of noisy judgements: A chooses between main's move and the other's, S gives the points; and the other way round; the mean of the two. For the Monte Carlo engine and for each of the other builds.
  "Something there" only if the Monte Carlo engine's chooser gain is above that of `prev` (main before the threat net) with the 95% interval of the difference above zero.
- **Classes, fixed now:** pieces left (9 or more besides pawns and kings, 5 to 8, up to 4); level (main's score within 100) or not; main in check; its move a capture or not; the Monte Carlo move a check, a capture, a quiet move that loses material by exchange, another quiet move;
  6 or more pawns blocked by pawns; kings on opposite wings with queens on. A class is a lead if there the Monte Carlo move is better than main's on average under S on one half of the opening lines (lower end above 0)
  and again above 0 on the other half. With about 12 classes one false alarm in the first half is likely; the second half is there for that.

**C. Tree values as training labels.** Same positions, only those not in check where main's move is no capture or promotion (the kind the trainer keeps). Labels: main after 5,000 nodes (today's data), after 10,000, the Monte Carlo root value at the time of 5,000 and of 10,000 nodes, and the mean of main at 5,000
and the tree at the time of 5,000. Truth: S's value of main's 100,000-node move, and A's. Every label is brought to expected score with one constant of its own, fitted on one half of the lines; the squared error is taken on the other half, and the reverse.
- **Goes on to a net** only if the tree value or the blend has at least 5% less squared error than main at equal time (blend against 10,000 nodes) with S as truth, interval clear of zero, and is no worse with A as truth. (Same mark as the labels that look ahead, 26 December.) Known limit: a smaller label error has not always
  meant a better net.

**D. Do checks deserve more search?** (added 21:22 UTC, before any game of any test.) The Monte Carlo engine's +38 for checks comes from searching them more than their share, not from a fact its net lacks (its `NETS-DESIGN.md`, 30 December).
Rustduck already reduces quiet checks by almost a ply less (merged 9 November, +12.9), exempts them from futility, and extends the reply by a ply (worth nothing: -1.4 [-14.7, +12.0]). Better *order* for them lost 30, quiet checks in quiescence -0.9.
Not tried in games: checks that the **move count** drops (depth 1 to 3, no exemption), and a reduction two plies smaller. An exemption from the exchange test had 192 games. Arms, 25,000 nodes, 2,000 games each, same binary:
`keep` quiet checks dropped neither by move count nor by exchange; `less` `LmrCheck1024` 963 -> 2048; `both`. **A lead** if an arm has its lower end above 0 and its centre at +8 or more: then 100,000 nodes on OpenBench. Three arms, so a lower end just above 0 is weak evidence. Else: a value for the next tune at most.

**Order and savings, fixed 21:30 UTC, still before any game** (one server with four slow cores): `K35` 2,000 games first. `P35` is played only if the upper end of `K35` is +20 or more, `K20` (1,000 games) too. Of test D `both` is played first; `keep` and `less` only if `both` scores +4 or more.
B and C in between. In B and C the Monte Carlo engine uses its whole time (early stop off: it saves time in games, it does not find other moves).

**Changed after the first 500 games of `K35`** (played on the laptop, same nodes; -47.6 [-66.5, -28.6]): its upper end is far below +20, so by the rule above `K35` is closed, its other 1,500 games are not played, and neither `P35` nor `K20` is owed.
Two arms are played all the same, as a check and not as a second chance: `P35` (does the mixing itself work? a net close to ours should cost little or gain) and `K10`, w = 0.10, constant 1.121, 1,000 games (if the correction carried news for our net, a small dose would show it first). Only `K10` with a lower end of +20 could reopen test A.

**22:00 UTC:** first 500 games of the control `P35`: +30.0 (155 won, 233 drawn, 112 lost; pairs 3, 52, 105, 79, 11). The mixing works, and the control gains where the correction loses. Its planned 2,000 games are finished on the server (1,500 on other openings) and pooled.
The bar stays that of the rules: a lead ("average several nets as teacher") if the lower end of all 2,000 is +20 or more.

**E. Is the average of our two nets a better teacher?** (written 22:02 UTC, before it was computed.) On the positions of test C (quiet, not in check): squared error of the static value against S and A, for the threat net alone, the net before alone, their mix at 0.35 and 0.5, and the correction net at 0.10 and 0.35.
Bar taken over from the teacher study of 29 December: a teacher is worth a test net only if it is at least 8% closer to deep searches than the threat net (interval clear of zero, S as truth). Each value scaled by a constant fitted on the other half of the lines.

**22:22 UTC, B and C started again before any result was looked at:** another agent's games had begun on the server in the middle of the timed searches, so "equal time" was not equal. Now each position is played in a pair: main searches its nodes, then the Monte Carlo engine gets the time main has just taken, under the same load.

**23:35 UTC, after B, C, E were read; a check of B only.** The shared server gave the Monte Carlo engine 13,500 positions in the time of 100,000 Rustduck nodes; at 10+0.1 on GitHub it gets about 60,000 a move, about 50,000 in the time of 100,000 of our nodes. So B is repeated with a fixed 50,000 simulations a move (same rules, same judges).
It can only soften B in the Monte Carlo engine's favour.

**23:37 UTC:** `K10` is not played: test E shows that a dose of 0.10 already makes the static value 1.5% [0.7, 2.3] worse, and it was only a check.

# Results

**Little or nothing.** No knowledge, net or label of the Monte Carlo engine makes Rustduck stronger. On the way: averaging Rustduck's own last two nets does gain a little when it is free, and that has nothing to do with the tree.

**A. The correction net: closed.** Free of charge at 25,000 nodes: -47.6 [-66.5, -28.6] in 500 games, where +20 was needed. A net trained on the older NNUE's errors is not the cause of the loss: refitted to today's net (K186n) the static error is as bad.

**The control: +15.3 [+6.6, +24.0], 2,000 games** (`P35`, the net before at 0.35, free; +30.0 in the first 500, +10.4 [+0.6, +20.3] in the 1,500 on the server). A real gain, so the mixing works, but below the bar of +20 at the lower end: **no lead by the rule.** With a third surviving training it would be +3 to +4 at fixed nodes.

**B. No kind of position is understood better.** Hundredths of a point a move against main at 100,000 nodes, 4,250 positions; the chooser is the gain of an ideal choice between the two moves:

| | average, S | average, A | ideal chooser | rank of the chooser among 52 engines |
|---|---|---|---|---|
| Monte Carlo, equal time on the crowded server (13,500 positions) | -0.738 [-0.864, -0.615] | -0.726 | +0.162 [+0.118, +0.208] | 50 |
| Monte Carlo, 50,000 simulations | -0.504 [-0.610, -0.407] | -0.500 | +0.156 [+0.118, +0.195] | 51 |
| main before the threat net | -0.106 [-0.185, -0.020] | -0.143 | +0.194 [+0.145, +0.249] | |
| an old build at 50,000 nodes | -0.329 [-0.420, -0.233] | -0.340 | +0.164 [+0.118, +0.213] | |

- Even a perfect judge would gain less from asking the Monte Carlo engine than from asking almost any other build of our own. -0.50 is about -385 Elo at 7.7 a hundredth, close to the 350 known.
- All 14 classes are negative under S with the interval below zero, bar one: quiet moves that lose material on the crowded server (35 positions, -2.7 [-5.9, +0.9]). No class was positive in both halves. Its checks: -1.2 and -0.9 where it chose one and main did not.

**C. Tree values are worse labels.** 3,174 quiet positions, squared error against the deep search, S as truth (A says the same): the tree at the time of 5,000 nodes +72% [+59, +87] against main's 5,000-node score; at the time of 10,000 +88% [+74, +104]; even with the time of 100,000 nodes +49% [+37, +61] against main's 10,000.
Any share of it in a blend makes the label worse. (Crowded server as in B, so the tree had about a quarter to a third of its usual work; the last figure shows that more work does not close the gap.) By the way: 10,000 nodes instead of 5,000 lower the error by 15% [9, 21] for twice the time.

**E. Static value on the same positions** (squared error against the threat net's, S as truth):

| | error |
|---|---|
| net before (weaker by 56 Elo) | +5.3% [-0.6, +11.0] |
| **both, old net at 0.35** | **-4.0% [-5.9, -2.2]** |
| both, half and half | -3.7% [-6.5, -0.7] |
| correction net at 0.10 / 0.35 | +1.5% [+0.7, +2.3] / +10.7% [+8.0, +13.6] |
| refitted correction at 0.10 / 0.35 | +1.4% / +10.3% |

The mean of our two nets is really closer to deep searches, but half of the 8% asked for a teacher.

**D. More search for checks: nothing.** `both` (kept from late pruning, and reduced by one more ply): **-0.3 [-9.2, +8.5]**, 2,000 games at 25,000 nodes. Below +4, so `keep` and `less` were not played. A gain of a few Elo is not excluded.

# Ranked list

Elo at fixed nodes unless said; "guess" marks what nobody has measured.

| | Idea | Measured in the Monte Carlo engine | Rustduck today, and earlier tests | Time a node; effort | Elo to expect in Rustduck |
|---|---|---|---|---|---|
| 1 | **Mean of our last two nets as the net's share of a blended label** (found on the way, not a Monte Carlo idea) | - | mix played free +15.3 [+6.6, +24.0]; 4.0% closer to deep searches, 8% asked. Labels blended with one net: +3.8 [-0.4, +8.0] over two seeds | none at play; one more scoring pass and a 1/10 net | +1 to +3 over the present blend, guess; one match would not show it |
| 2 | A tune value for checks (`LmrCheck1024`, exemption from the move count) | fixed bonus +38 | already reduced a ply less (+12.9 when merged), exempt from futility; order -30, quiescence -0.9, extension about 0; here -0.3 [-9.2, +8.5] | none; one line in the next tune | 0 to +2, guess |
| 3 | Correction net, beside the net or folded in | +23, +14, +11, and +10 on the clock | test A: -47.6 [-66.5, -28.6] free; static value 10.7% worse | - | below 0: closed |
| 4 | Tree values or blends as labels | - | test C: 49 to 88% more squared error | - | below 0: closed. Visit counts have no use without a move head |
| 5 | Asking the tree, or learning its kind of positions | veto by Rustduck +34 free, -4 on the clock (the other way round) | test B: ideal chooser 50th and 51st of 52; 26 December: no better than a second search | - | closed, both ways |
| 6 | Policy net for order, reductions, root; small move head | the policy is where its nets paid, +13 to +29 | perfect order at root and PV nodes saves 18.7% of nodes, the real net none; sparing late quiets, free, -0.3 [-12, +12]; a much better ranker (AUC 0.94) lost 2 to 48 | about 17 us a call against about 2 | closed; no new reason found |
| 7 | Spread of values as uncertainty; time use | spread +18, stop share -25, more clock -2 | 28 December: a forecast must correlate 0.7 with the true size, ours 0.37; fitted stopping -5; `TmLateTilt` +0.1 | - | closed; its time rules are weaker than ours |
| 8 | Speed: units grouped by activity, profile-guided build, line ends, timing side by side | grouping about 20% of one layer, profile 1 to 2%, 1.12 to 1.23 times in all | all in place: neuron order refitted for every net, released builds profile-guided, slider lines from 2 KB, exact interleaved timing. Remembered line ends touch about 5% of our time | - | under 1%, guess |

**Next steps.** (1) If a label pass is made for the next net anyway, score with both nets and store the mean; no separate project. (2) Check values go on the next tune's list. Nothing here deserves a net run or a long test of its own.

**What is not proven.** Games were at 25,000 nodes, not 100,000 and not on the clock. Test A used one way of mixing; its loss is large and its static error agrees, so another weight is unlikely to turn it. In B and C the judges are alpha-beta engines, one of them Rustduck; blind spots that both share would not show.
In C the tree worked on a crowded server. For the Monte Carlo engine itself: K186 makes the static value of quiet positions worse, although it gained there in games, so static error does not rank its nets.

Scripts: `research/mcts-lessons-1230/` (`all.sh`, `arms.py`, `m50k.py`, `an.py`, `games.sh`).
