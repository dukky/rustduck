# Four stronger engines at equal nodes: net, search or speed? (28 Dec 2026)

Question (owner): Stockfish 19, Gaia 4.5.2, Triumviratus 9.0 and Incipit 0.7.0 beat Rustduck 1.1 clearly at equal
nodes. How much of that is their net, how much their search, and where in the game does it happen? Report and data only.
All four are black boxes: published binaries or builds, UCI commands, their answers. Nothing here is from their code.

## Rules, written before any result below was looked at

Known when this was written: the match scores of 27 Dec (Elo and pairs only) and OpenBench 175 and 179
(`wide` +23.8, `rel512` +79.9 against `a-s1` at 100k nodes, our search on both sides).

**Judges.** PlentyChess 8.0.0 and Obsidian 16.0, neither of them compared here. Every table based on a judge gives
the mean of both; a finding counts only if both agree in sign. Stockfish judges nothing. A judge's centipawns become an
expected score by a logistic scale fitted for that judge on game results (match games: with a constant for the
stronger side, left out afterwards). The judges are engines too: whose training data they share is unknown.

**Intervals.** 95%, bootstrap by game (by opening pair for match games), 1,000 draws (200 for rank measures).

**1. Existing games.** 120 opening pairs (240 games) of each of the eight matches at 25k and 500k nodes, drawn with a fixed seed,
every position judged at 300k nodes by each judge.
- Points account: result minus the judge's expectation at the start = what they gave away minus what we gave away, move by move.
  Reported by phase (pieces besides pawns and kings, 0 to 24: opening >= 18, middlegame 8 to 17, endgame < 8), by material and by
  size of the single drop (large: >= 0.10 of a point; small: the rest). A judge's noise adds to both sides alike, so only
  the difference between the sides is read as a gap.
- Losses: "one large mistake" = one drop of ours holds at least half of what we lost net; "slow decline" = no drop of 0.10
  or more; the rest "several".
- Thrown away: expectation reached >= 0.80 and not won; >= 0.40 (after move 20) and lost. For both sides.
- Scores part: first move from which both engines' scores, each on its own scale, differ by >= 0.15 for two moves of each side.
  Right = nearer to the judges there; the game result is the second witness.

**2. Nets alone.** 3,740 whole games of the held-out Lc0 month (T80 March 2024, scoring only, 239,011 positions), quiet
ones (not in check, no capture or promotion that gains or holds material). Scale of each engine fitted on half the games, scores on the other half.
Measures: log-loss against the result; squared error, rank correlation and same-game ordering against the judges at 1M nodes on about 11,000 positions (3 a game).
Second set, because our nets saw other Lc0 months: about 11,000 quiet positions from the match games, judges only.
- Pure static evaluation where an engine has a command for it. For all engines alike also `go depth 1`, which mixes in
  captures search and whatever else an engine does at depth 1; these numbers are never compared with pure ones.
- A net counts as better if the interval of the difference leaves out 0 against the results and against both judges.

**3. The same search with the other net.** The direct test, if an engine has a static command: Rustduck 1.1's own
search, unchanged, asks that engine's evaluation command for every evaluation instead of its net (times one constant that brings it to our scale).
- Check first: the same detour through our own net must give the node counts and moves of plain Rustduck.
- Matches at 25k nodes against that engine itself, at least 1,000 games; and again at 100k nodes, at least 400.
- Net share = Elo of (our search, their net) minus Elo of (our search, our net). Search share = what is left to 0. Our search is tuned to our net,
  so the net share is more likely too low than too high.

**4. Nets without a static command, and relations.** Our 1/10-scale nets `a-s1`, `wide` and `rel512` with the same search, 25k nodes, 1,200 games each against Stockfish 19: how much of the gap
relations close, and a line from measured evaluation error to Elo. Where section 3 is possible the line is tested on it; it is used for other engines
only if it lands within 40 Elo there.

**5. Search.** 6,000 positions (half Lc0 games, half match games, not in check). Every engine at 25k and 500k nodes; every move chosen by anybody
judged by both judges at 1M nodes after the move. Loss = best judged move minus chosen move, in points. Reported for all
positions and for those where our static evaluation is as near to the judges as theirs (within 0.03 of a point). Our own loss at 12.5k,
25k, 50k, 100k and 500k nodes turns a difference into "times the nodes".

**6. Speed.** Rustduck at twice the nodes of Stockfish and Incipit (1M against 500k), 600 games each: what 1.8 to 2 times the nodes are
worth at the length of a 10+0.1 move. Clock gap = net + search + this.

**Split.** Ranges, not single numbers: from the interval of each match and from the disagreement of the methods.

**Changes to the rules, made after the probe of the commands and before any result (28 Dec):**
- All four engines have a static command (`eval`; Stockfish, Gaia and Triumviratus also print the raw net value, which is what is used).
  So section 3 is possible for all four, and no engine needs the line of section 4.
- Section 4 as written needs `a-s1`, `wide` and `rel512` on a public runner. They are unpublished, so they stay off it. In their place: older published
  nets of ours (5 Nov, 11 Dec, 13 Dec) as evaluators, for the line from evaluation error to Elo; and matches of (our search, their net)
  against (our search, our net) at 100k nodes, which can be set beside +79.9 for `rel512` against `a-s1` at the same nodes.
- Incipit's command takes 2.4 ms and Stockfish's 0.7 ms, so their matches are smaller: Incipit at least 300 games at 25k; no 100k match for these two.
- Incipit stopped before the limit in most 25k-node searches of the probe (13,561 to 25,070). Its real nodes are counted in section 5.

## Results

### 1. Where the points go (1,920 match games, 202,550 positions, both judges)

Points a game in hundredths from our side, [95% by opening pair]. The account adds up to result minus the judges' expectation at the start.

| match | total | opening | middlegame | endgame | drops of 0.10 and more | 0.03 to 0.10 | under 0.03 | large mistakes a game, us / them |
|---|---|---|---|---|---|---|---|---|
| Stockfish 25k | -30.4 [-33.5, -26.9] | -19.1 | -8.5 | -2.7 | -17.5 | -8.7 | -4.0 | 1.70 / 0.67 |
| Gaia 25k | -30.6 [-33.8, -27.5] | -19.2 | -9.4 | -1.8 | -16.0 | -9.6 | -5.0 | 1.65 / 0.76 |
| Triumviratus 25k | -31.0 [-33.8, -28.5] | -19.2 | -9.6 | -2.1 | -16.2 | -9.8 | -5.0 | 1.48 / 0.59 |
| Incipit 25k | -24.8 [-28.1, -21.2] | -14.9 | -8.6 | -1.2 | -16.4 | -6.9 | -1.4 | 1.89 / 0.98 |
| **all four, 25k** | -29.2 [-30.8, -27.6] | **-18.1** [-19.4, -16.9] | -9.0 [-10.1, -8.0] | -2.0 [-2.7, -1.3] | -16.5 [-17.9, -15.2] | -8.7 | -3.8 | 1.68 / 0.75 |
| Stockfish 500k | -26.0 [-27.9, -24.2] | -15.8 | -7.7 | -2.3 | -4.7 | -10.7 | -10.4 | 0.65 / 0.32 |
| Gaia 500k | -26.9 [-28.7, -25.0] | -16.2 | -8.1 | -2.3 | -5.8 | -9.7 | -11.0 | 0.65 / 0.26 |
| Triumviratus 500k | -27.3 [-29.4, -25.4] | -15.1 | -9.1 | -2.8 | -6.5 | -10.1 | -10.3 | 0.65 / 0.25 |
| Incipit 500k | -16.7 [-20.0, -13.3] | -10.8 | -4.2 | -1.5 | -4.0 | -5.9 | -6.5 | 0.71 / 0.43 |
| **all four, 500k** | -24.2 [-25.4, -23.0] | **-14.5** [-15.5, -13.5] | -7.3 [-8.1, -6.5] | -2.2 [-2.7, -1.7] | -5.3 [-6.1, -4.4] | -9.1 | -9.6 | 0.67 / 0.32 |

- Opening means 18 to 24 points of pieces left (all or nearly all on the board), so this is mostly moves 8 to 30, out of book. 60 to 62% of the gap
  is lost there, 30% in the middlegame, 7 to 9% in endgames. A move costs us 1.03 / 0.60 / 0.12 hundredths more than them at 25k (opening / middlegame / endgame), 0.71 / 0.45 / 0.11 at 500k.
  With queens on: 74% of it. Both judges agree in sign in every cell.
- 25k: more than half of the gap is large mistakes. 500k: a fifth; the rest is many small drops. The sizes depend on the judge (large: -18.7 and -15.4 at 25k), the direction does not.

| match | losses | one large mistake | several | slow decline | we had 0.80 and did not win | they had 0.80 and did not win | we had 0.40 after move 20 and lost | they had that and lost |
|---|---|---|---|---|---|---|---|---|
| all 25k | 611 | 38% | 39% | 23% | 183 of 233 | 33 of 644 | 180 of 529 | 23 of 924 |
| all 500k | 499 | 18% | 24% | 58% | 118 of 152 | 25 of 524 | 62 of 523 | 8 of 934 |

An expectation of 0.80 is the judges' view for equal players, so part of "not won" is only the stronger opponent; the comparison with their side is the point.

Scores part (0.15 of a point for two moves of each side, each engine's score on its own scale):

| match | games where they part | opening / middlegame / endgame | we are the optimist | they are nearer to the judges |
|---|---|---|---|---|
| Stockfish, Gaia, Triumviratus, Incipit 25k | 42%, 38%, 33%, 26% | 50/27/23, 62/24/13, 56/21/23, 56/21/24% | 97, 97, 97, 89% | 86, 87, 86, 73% |
| the same at 500k | 39%, 30%, 35%, 19% | 45/25/30, 59/19/22, 37/35/28, 37/24/39% | 99, 97, 98, 98% | 63, 56, 72, 50% |

The game result backs them in 76 to 96%, but that is no independent witness: they win most games. At 500k nodes the judges (300k) see no more than the players, so 63/56/72/50% says little.
That we are nearly always the optimist is partly built in: whoever is outplayed has believed too long in his position.

### 2. Nets alone: the raw static values

All four have an `eval` command that answers without a search (Stockfish, Gaia and Triumviratus also give the raw net value, used here).

**a) Lc0 games (held-out month).** 88,510 quiet positions of the test half; log-loss against the result. Rustduck 1.1: 0.6326 (opening 0.6652, middlegame 0.6052, endgame 0.6110).

| difference from Rustduck 1.1 | all | opening | middlegame | endgame | stored score under 50 | 400 and more |
|---|---|---|---|---|---|---|
| Stockfish 19 | -0.0023 [-0.0034, -0.0012] | -0.0011 [-0.0028, +0.0007] | -0.0048 [-0.0074, -0.0022] | -0.0022 [-0.0041, -0.0003] | -0.0006 | -0.0123 |
| Gaia 4.5.2 | -0.0032 [-0.0043, -0.0020] | -0.0021 [-0.0038, -0.0003] | -0.0064 [-0.0089, -0.0036] | -0.0024 [-0.0042, -0.0005] | -0.0015 | -0.0129 |
| Triumviratus 9.0 | -0.0040 [-0.0051, -0.0029] | -0.0025 [-0.0041, -0.0010] | -0.0057 [-0.0085, -0.0027] | -0.0048 [-0.0069, -0.0030] | -0.0012 | -0.0195 |
| Incipit 0.7.0 | +0.0016 [+0.0002, +0.0029] | +0.0014 [-0.0003, +0.0032] | -0.0015 [-0.0039, +0.0010] | +0.0041 [+0.0009, +0.0075] | +0.0019 | +0.0088 |
| Clover 9.1 | +0.0110 | +0.0045 | +0.0112 | +0.0191 | +0.0062 | +0.0607 |
| our nets of 13 Dec / 11 Dec / 5 Nov | +0.0015 / +0.0034 / +0.0311 | | | | | |

Squared error (x 10,000) against the judges at 1M nodes, 11,163 of these positions. Rustduck 1.1: 119.0.

| difference from Rustduck 1.1 | all | opening | middlegame | endgame | judged 0.4 to 0.6 | decided (outside 0.2 to 0.8) |
|---|---|---|---|---|---|---|
| Stockfish 19 | -8.9 [-13.1, -5.0] | -3.6 [-8.0, +0.8] | -25.0 [-35.4, -15.3] | -5.2 [-14.6, +2.9] | -2.0 [-5.1, +1.4] | -57.0 [-72.9, -40.4] |
| Gaia 4.5.2 | -11.1 [-15.3, -7.0] | -3.3 [-7.7, +1.3] | -31.3 [-41.1, -21.4] | -9.3 [-19.4, +0.1] | -5.1 [-8.2, -2.0] | -55.3 [-70.8, -38.9] |
| Triumviratus 9.0 | -17.9 [-21.9, -14.2] | -10.8 [-15.0, -6.5] | -33.2 [-42.3, -24.5] | -20.0 [-29.2, -11.3] | -7.9 [-10.9, -4.9] | -71.3 [-86.8, -55.8] |
| Incipit 0.7.0 | -10.7 [-14.9, -6.5] | -15.1 [-19.4, -10.9] | -19.8 [-28.4, -10.3] | +12.3 [+0.5, +23.0] | +1.6 [-1.5, +4.7] | -39.8 [-55.8, -23.9] |
| our nets of 13 Dec / 11 Dec / 5 Nov | +3.1 / +6.7 / +114.4 | | | | | |

**b) Match games.** 57,671 quiet positions of the test half against the judges at 300k nodes. Rustduck 1.1: 133.3 (opening 177, middlegame 171, endgame 78).

| difference from Rustduck 1.1 | all | opening | middlegame | endgame | material level | 1 or 2 pawns apart | same-game order right (ours 82.7%) |
|---|---|---|---|---|---|---|---|
| Stockfish 19 | -36.3 [-44.4, -27.8] | -53.0 | -59.3 | -9.7 | -31.1 | -48.4 | 87.0% |
| Gaia 4.5.2 | -42.8 [-50.5, -34.1] | -62.7 | -63.2 | -15.6 | -36.4 | -54.2 | 87.3% |
| Triumviratus 9.0 | -44.2 [-52.3, -36.0] | -65.8 | -63.1 | -16.9 | -38.5 | -54.4 | 87.7% |
| Incipit 0.7.0 | -32.1 [-41.6, -21.9] | -60.2 | -51.9 | +0.4 | -34.6 | -42.2 | 86.5% |
| Clover 9.1 | +22.0 [+15.6, +27.8] | -7.9 | +12.1 | +49.5 | +11.3 | +24.0 | 81.2% |
| our net of 13 Dec | -6.8 [-9.9, -3.9] | -12.4 | -9.1 | -1.4 | -7.4 | -6.9 | 83.7% |

The two sets lean opposite ways. Lc0 games are home ground for our nets (other months of the same source), the match positions are the ones our 1.1 net
*chose* to go into, so its own errors are over-represented: our older net looks better there, though it is worse on (a). The true difference lies between: 7 to 15% less error than ours on (a), 24 to 33% on (b).

**Rule** (better against the results and both judges): **met by Stockfish, Gaia and Triumviratus; not by Incipit**, whose net is better against the judges and slightly worse against Lc0 results.
`go depth 1` turned out to be no use: Stockfish and Triumviratus print a score normalised by material there, which one scale cannot undo (log-loss +0.046 for both).

**c) Quiet against tactical positions** (exploratory: added after the first direct matches, when nets with a small edge in (a) turned out to be worth so much).
Tactical: not in check, and a capture or promotion that gains or holds material is available. A search evaluates many of these; our loss figures never separate them.

| difference from Rustduck 1.1 | quiet, Lc0 results (log-loss x 10,000) | tactical, Lc0 results | quiet, match games, judges (ours 135) | tactical, match games, judges (ours 466) |
|---|---|---|---|---|
| Stockfish 19 | -23 [-34, -12] | -50 [-69, -28] | -35 [-44, -28] | -110 [-122, -98] |
| Gaia 4.5.2 | -32 [-43, -23] | -68 [-86, -46] | -43 [-50, -35] | -141 [-152, -131] |
| Triumviratus 9.0 | -40 [-51, -31] | -71 [-91, -52] | -45 [-52, -37] | -141 [-152, -130] |
| Incipit 0.7.0 | +16 [+2, +29] | -12 [-31, +9] | -33 [-41, -24] | -130 [-141, -120] |
| Clover 9.1 | +111 | +101 | +23 | +63 |
| our net of 13 Dec | +15 | +18 | -7 | -9 |

Our error is 3.5 times as large there, and the gap in points of error about three times as large as on quiet positions.

### 3. Our search with their net

Check: Rustduck with its own net behind the same pipe searches the same nodes and plays the same moves (output identical, 70,071 nodes).

| engine | nodes | Rustduck 1.1 against it | our search with its net against it | net share | search share |
|---|---|---|---|---|---|
| Stockfish 19 | 25k | -252 [-268, -237] | -118 [-131, -106] (1000 games) | **+134** [+114, +154] = 53% [47, 59] | 118 [106, 131] |
| Gaia 4.5.2 | 25k | -250 [-265, -235] | -113 [-124, -102] (1000 games) | **+137** [+118, +156] = 55% [49, 60] | 113 [102, 124] |
| Triumviratus 9.0 | 25k | -253 [-267, -239] | -132 [-144, -121] (1000 games) | **+120** [+102, +139] = 48% [42, 53] | 132 [121, 144] |
| Incipit 0.7.0 | 8k | -208 [-225, -192] | -84 [-110, -60] (340 games) | **+124** [+94, +154] = 59% [47, 72] | 84 [60, 110] |
| Stockfish 19 | 8k | -232 [-250, -215] | -105 [-120, -90] (1000 games) | **+127** [+104, +150] = 55% [48, 62] | 105 [90, 120] |
| Triumviratus 9.0 | 100k | -233 [-252, -214] | -144 [-161, -128] (400 games) | **+89** [+63, +114] = 38% [29, 47] | 144 [128, 161] |

The net share's interval combines those of both matches. The 25k figures of Rustduck 1.1 are last night's (1,200 games, another run, the same book and rules).

Each net in our search against Rustduck 1.1 itself (same search on both sides, so only the net differs):

| net | nodes | games | Elo |
|---|---|---|---|
| Gaia 4.5.2 | 25k | 1,020 | +193.6 [+179.5, +208.3] |
| Triumviratus 9.0 | 25k | 1,020 | +171.0 [+157.3, +185.1] |
| Stockfish 19 | 25k | 918 | +153.5 [+138.6, +168.8] |
| Clover 9.1 | 25k | 380 | -98.6 [-122.1, -75.9] |
| ours of 13 Dec (1.0) | 25k | 680 | -22.5 [-40.1, -5.1] |
| ours of 5 Nov | 25k | 560 | -551 [-620, -501] |
| Triumviratus 9.0 | 100k | 400 | +142.0 [+119.8, +165.4] |

One shard ran into the job's time limit; its last matches are shorter (stopped by the clock, not by the score).

### 4. Relations, and evaluation error against Elo

- `rel512` gained +79.9 [+73.8, +86.1] over its control at 100k nodes; Triumviratus's net gains +142 [+120, +165] over ours in the same kind of match at the same nodes. **Relations would close
  about 56% (45 to 72%) of the net gap**, if a full-size net gains as much as a 1/10 one and the two gains are of the same kind. Neither is known. Against the engine itself, a net's gain counted 0.63 to 0.87 of its gain against ourselves,
  so read it as about +50 to +70 against these engines at equal nodes, less the time relations cost (1.5 to 1.8 times a node).
- The line from error to Elo **fails**, so by the rule it is not used. From our own nets and Clover's, 9 to 18 points less error on Lc0 positions would be worth roughly 35 to 125 Elo, least where the real gain is large (Stockfish 35 to 65 against 154); the real nets are worth 154 to 194.
  Loss on quiet Lc0 positions, our usual screen, does not see most of what these nets do better.

### 5. Search: quality of the chosen move

5,999 positions, every chosen move judged by both judges at 1M nodes. Loss a move in hundredths of a point; difference: theirs minus ours [95%].

| engine | 25k | difference | 500k | difference | difference at 25k where both static values are equally near the judges | our nodes for its 25k quality |
|---|---|---|---|---|---|---|
| Rustduck 1.1 | 2.238 | | 1.172 | | | |
| Stockfish 19 | 1.691 | -0.55 [-0.68, -0.41] | 0.815 | -0.36 [-0.43, -0.29] | -0.42 [-0.60, -0.25] | 83k (3.3x) |
| Gaia 4.5.2 | 1.617 | -0.62 [-0.76, -0.47] | 0.796 | -0.38 [-0.45, -0.31] | -0.46 [-0.63, -0.32] | 100k (4.0x) |
| Triumviratus 9.0 | 1.555 | -0.68 [-0.81, -0.55] | 0.768 | -0.40 [-0.47, -0.34] | -0.41 [-0.55, -0.26] | 125k (5.0x) |
| Incipit 0.7.0 | 1.642 | -0.60 [-0.73, -0.47] | 0.845 | -0.33 [-0.39, -0.26] | -0.50 [-0.67, -0.35] | 94k (3.8x) |

- By phase at 25k the difference is largest in the middlegame (-0.92 to -1.13), then the opening (-0.46 to -0.68), then endgames (-0.15 to -0.34). In the games more points go in the opening because more is still open there and it lasts as long.
- For the quality all four reach with 500k nodes we need more than 500k; how much more was not measured.
- Equal static values at the root leave 60 to 84% of the difference. That is **not** the search share: the net also judges every position below the root.
- Nodes to a depth (50 positions, last night's data), ours divided by theirs at depth 14: Stockfish 3.2, Gaia 1.4, Triumviratus 4.4, Incipit 3.0. Depth reached with 25k nodes: ours 9.8; 11.9, 9.8, 12.6, 11.8. Gaia is as strong as the others at our
  own nominal depth, so depth labels do not explain the gap.
- Correction: the note above that Incipit stops before its node limit was wrong. Only its last printed line comes early; its time for 25k and 500k nodes (20 s and 369 s a runner) fits the full number.

### 6. Speed

Rustduck with 1M nodes against 500k: Stockfish -159.1 [-171.1, -147.4], Incipit -77.7 [-92.4, -63.3] (600 games each). At equal nodes it was -201.8 and -119.1, so twice the nodes bring **+43 [+26, +60] and +41 [+21, +62]**. We make 1.8 to 2.0 times their nodes, so speed gives us about 35 to 43.

## The split

| | total | net | search | speed |
|---|---|---|---|---|
| Stockfish 19, 25k nodes | 252 | 134 (114 to 154) = 53% [47, 59] | 118 (106 to 131) | none at equal nodes |
| Gaia 4.5.2, 25k nodes | 250 | 137 (118 to 156) = 55% [49, 60] | 113 (102 to 124) | none at equal nodes |
| Triumviratus 9.0, 25k nodes | 253 | 120 (102 to 139) = 48% [42, 53] | 132 (121 to 144) | none at equal nodes |
| Incipit 0.7.0, 8k nodes | 208 | 124 (94 to 154) = 59% [47, 72] | 84 (60 to 110) | none at equal nodes |
| the three strongest, 10+0.1 (172 to 178) | 175 | 75 to 100, extrapolated | 115 to 140, extrapolated | 35 to 43 in our favour |

- Order matters: the net share is measured on top of our search. Our search margins were tuned on our net, theirs on theirs, so part of "search" may be the fit between the two; the net share is more likely too low.
- **On the clock** nothing was measured directly with their nets. The net share falls with length (Triumviratus: 120 at 25k, 89 at 100k, 38% of the gap there). If 38 to 48% holds at 500k: net 75 to 100, search 115 to 140, less 35 to 43 for our speed.
  Speed is not independent of the net: theirs cost them time, and would cost us time.

## What cannot be separated

1. The fit of a net to its search (tuned margins, correction of the evaluation) from either part.
2. The net share at 500k nodes and on the clock: extrapolated from one engine at 100k.
3. Net inputs from training data and size. Relations are the best-supported guess: Stockfish publicly names threat features in its nets since [version 18](https://stockfishchess.org/blog/2026/stockfish-18/), and the gap is widest on tactical positions.
4. The judges' own taste. They are engines with nets of the same generation; both agree in sign everywhere, but the size of errors differs between them by up to a half.
5. Incipit's split rests on 8k nodes because its evaluation command is slow.

## Not done as planned

- `a-s1`, `wide` and `rel512` were not run against Stockfish: they are unpublished and the runners are public. Nothing of them was uploaded.
- 100k matches only for Triumviratus, the one with a fast enough evaluation command. Incipit at 8k instead of 25k nodes and 340 games, for the same reason (changed after the timing check, before any result of it).
- Six of 202,550 judgements by Obsidian are missing (searches that never ended); the value before is used.

## Data

Branch `learn-1228`, `scripts/top/` (tools and positions); GitHub runs 52204211504 (engines), 52204998769 (static values), 52205001141 (judges on games; cancelled after its results were complete but for six), 52221363160 and 52227487813, 52237697874 (judges),
52217463533 (searches), 52208271355 (check), 52209026466, 52240024983, 52213017115, 52224269306, 52244185217, 52242019857, 52225347502 (matches).
