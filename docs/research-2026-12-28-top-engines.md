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
