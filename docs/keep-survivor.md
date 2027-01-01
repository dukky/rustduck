# Keep one pruned quiet that survives the captures (1 January 2027)

Branch `keep-survivor-0101`, rule in `src/keep.rs`. The study behind it, with all figures, is on `quiet-survivors-0101` (docs/quiet-survivors-result-2027-01-01.md); the idea came from docs/quiet-survivors-2027-01-01.md.

**Rule.** In a null-window node outside check, depth 1 to 3, a quiet that the move count or futility would prune is kept if it still stands above alpha after the opponent's captures (quiescence of the child). One a node.
**Why a gate.** Asked about every pruned quiet, the rule is worth +25.4 [19.2, 31.6] at 25,000 and +24.8 [14.9, 34.7] at 100,000 nodes a move, but takes 1.6 times the time: the question needs a net evaluation.
**Gate.** static value + half of what this piece on this square lately gained (768 entries) + 72 if it leaves the attack of a lesser piece + 56 if it newly attacks a dearer or unguarded piece, over alpha + 10; and the move loses no exchange. Fitted on 2.0 million pruned quiets of 1,750 positions of our own games (half to fit, half to read): it asks about 4.1% of them and finds 42% of those worth keeping; the first gate (static value + gain) asks 4.8% for 37%. At depth 4 and more 119,000 pruned quiets held 12 worth keeping.
**Cost.** +4.0% instructions a node over 60 positions of 300,000 nodes: questions 2.7%, gate 1.0%, the table 0.3%.

## Bar, written before any game of this form
10+0.1, 8,000 games against main: proposed as a patch if at least +3 with the lower end above 0; closed if the upper end is under +3; between, one repeat at 60+0.6 decides. Beside it 25,000 fixed nodes, 4,000 games, expected about +11 (42% of +25).
