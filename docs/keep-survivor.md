# Keep one pruned quiet that survives the captures (1 January 2027)

Branch `keep-survivor-0101`, rule in `src/keep.rs`. The study behind it, with all figures, is on `quiet-survivors-0101` (docs/quiet-survivors-result-2027-01-01.md); the idea came from docs/quiet-survivors-2027-01-01.md.

**Rule.** In a null-window node outside check, depth 1 to 3, a quiet that the move count or futility would prune is kept if it still stands above alpha after the opponent's captures (quiescence of the child). One a node.
**Why a gate.** Asked about every pruned quiet, the rule is worth +25.4 [19.2, 31.6] at 25,000 and +24.8 [14.9, 34.7] at 100,000 nodes a move, but takes 1.6 times the time: the question needs a net evaluation.
**Gate.** static value + half of what this piece on this square lately gained (768 entries) + 72 if it leaves the attack of a lesser piece + 56 if it newly attacks a dearer or unguarded piece, over alpha + 10; and the move loses no exchange. Fitted on 2.0 million pruned quiets of 1,750 positions of our own games (half to fit, half to read): it asks about 4.1% of them and finds 42% of those worth keeping; the first gate (static value + gain) asks 4.8% for 37%. At depth 4 and more 119,000 pruned quiets held 12 worth keeping.
**Cost.** +4.0% instructions a node over 60 positions of 300,000 nodes: questions 2.7%, gate 1.0%, the table 0.3%.

## Bar, written before any game of this form
10+0.1, 8,000 games against main: proposed as a patch if at least +3 with the lower end above 0; closed if the upper end is under +3; between, one repeat at 60+0.6 decides. Beside it 25,000 fixed nodes, 4,000 games, expected about +11 (42% of +25).

# Second form: depth 2 and 3 only, with the child's hash entry (2 January 2027)
Branch `keep-survivor-d23-0102`. The first form ended at -3.5 [-8.3, 1.2] on the clock (5,396 games), +15.3 [9.1, 21.6] at 25,000 and +4.9 [-1.6, 11.5] at 100,000 nodes.
**Why depth 2 and 3.** Without a gate the rule is worth +21.9 [14.7, 29.2] at 25,000 nodes from depth 2 on (3,000 games, all nodes counted), +25.4 from depth 1 on with about twice the questions.
**Gate.** As before, but the forecast may miss alpha by 20, and for moves up to 40 further off the move's own hash entry is looked up: if it says good the move is asked about, if it says bad not. On 382,000 pruned quiets at depth 2 and 3 in searches of 100,000 nodes: 5% need the net, 68% of those worth keeping are found (first gate there: about 45%).
**Cost.** +3.7% instructions a node over 60 positions of 300,000 nodes: questions 2.7%, gate 0.8%, table 0.2%.
**Rule, fixed before its games.** It plays only if the ungated rule from depth 2 on is worth +13 or more at 100,000 nodes. Then 100,000 nodes, 4,000 games: at least +9, and at most 4% of time a node; else the bet is closed. After that 10+0.1, 8,000 games: proposed at +3 or more with the lower end above 0.
**Closed, 2 January:** +4.0 [-1.6, 9.6] at 100,000 nodes, 4,024 games, where +9 was asked; the ungated rule had +19.8 [14.3, 25.4]. Closing note, with the side effect of the sifting on the node's bound: docs/quiet-survivors-result-2027-01-01.md on `quiet-survivors-0101`.

# Mended form (2 January 2027, after the coordinator's order to check the two points)
Branch `keep-survivor-exact-0102`. Nothing was played before this was written.
1. **The fault was real.** With its gate shut the second form left main's tree in 85 of 200 positions at 100,000 nodes: it dropped refused moves, and raised the node's bound, where main goes on move by move. Now main's own two short cuts and its move-by-move prunes run as they are and only leave the moves to ask about in the lists. Gate shut: 0 of 200 positions differ (every depth, score, move and node count), bench 134095. The open form differs from the second form in 92 of 200, although both have bench 123279.
2. **In play it keeps what the logs promised** (`research/keep-survivor/audit.py`, 200 positions of 100,000 nodes, one node in 16 audited): where the ungated rule keeps a move at depth 2 or 3, the gated one keeps one in 72%, the same move in 70% (1,170 nodes). The second form had 73 and 71%, so it did not lose its gain there. It asks 29 times and keeps 0.58 moves for 1,000 nodes; its questions are 0.5% of the nodes. With the gate shut nothing else differs from main.
   The moves it misses are the surprises: their static value lay 63 under alpha on average, that of the moves found 10.
**Price:** +4.0% instructions a node (60 positions of 300,000 nodes; time not measured).
**One match, bar as set in the closing note:** 100,000 nodes, 4,000 games against main. At +13 or more it goes to the clock (10+0.1, 8,000 games, +3 with the lower end above 0); under that the bet is closed for good. Expected from the share, 70% of the ungated +19.8: +14.

# The price, last step (2 January 2027)
OpenBench 255, the mended form at 100,000 nodes: +8.1 [+2.5, +13.6], 4,012 games. Under +13. One more step on speed only, trees unchanged; allowed on the clock if real time is at most 2% above main.
**Result: 2% cannot be reached. Best form +4.3% [3.8, 4.9]. Closed.**
Time on the Mac (M3), two workers, 200 positions of 300,000 nodes, each played A B B A (`pairs.py`; middle 80% of the pairs, 95% interval); instructions over 60 positions (`ipp.sh`). Forms that do part of the work and keep nothing play main's tree (`part.py`):

| work done | instructions | time over main |
|---|---|---|
| table of gains, learnt at every valued node | +0.6% | +0.5% [0.3, 0.7] |
| + cheap test on every quiet | +0.6% | +1.0% [0.8, 1.2] |
| + new attack, hash entry, exchange | +1.3% | +2.3% [2.0, 2.5], repeat +2.5% [2.1, 2.8] |
| + make the move | +1.8% | 0.2% [0.0, 0.5] more |
| + its value | +3.9% | 1.9% [1.6, 2.3] more; in all +5.3% [4.9, 5.7] |
| whole rule, 41b0b689 | +4.1% | **+4.7% [4.1, 5.4]** |

**The floor.** The questions make 0.022 net calls a node, 4.4% of all net calls (0.51 a node), and the net is more than half of the time. That alone is 1.9%, with the moves made 2.2%, before any gate or table. The table must learn from every value, or the gate decides otherwise, so a cheaper bound cannot replace the value without changing trees. With the table and the cheap test as they are it is about 3%; I know no exact way below that.
**Tried, trees equal on all 200 positions:** hash entries of the near moves requested together, weight rows and correction entries requested early (this branch): -0.3% [-0.7, +0.1]. A first pass without branches and a reach table ahead of the attack look-ups: -0.1% [-0.6, +0.4], dropped. The gate's own lines hold only about 0.7% of the profile; the rest of its time I could not place.
