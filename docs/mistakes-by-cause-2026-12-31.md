# Our mistakes sorted by cause (31 December 2026)

ANSWER-PLACEHOLDER

---
# Rules, written before any result

**Question.** Not when Rustduck errs, but what kind of thing it did not understand, by share of expected score lost.

**Material.** Its own turns in 15,900 rating games against 15 opponents (six ladders of 24 to 29 December, 120+1). Engine examined: main 6f4805ab (net with attack inputs), which searches the positions again.
Turns after the book, own score then between 5 and 95% expected, 8 or more pieces, more than one legal move. Sampled with known probabilities, more often where the scores of the next three turns fell (the fall seen by either side);
every figure is weighted back, so it speaks of all such turns. **Set aside at the start: 40% of the opening lines**, by a hash of the line. Everything exploratory uses the other 60%.

**Judges.** Two outside engines, each with a net of its own (PlentyChess 8, Obsidian 16), used as programs only; nothing is trained on them. Scores become expected score (scales 82 and 88, from an earlier study; ours is fitted) and are averaged.
1. Screen: our engine 250,000 nodes; both judges 200,000 at the root, then 200,000 after each move named by any of the three.
2. Where our move loses 2 hundredths or more, and for a tenth of the other differing moves: both judges again, 1,000,000 nodes after our move and after the best one. Only this second figure, never the one that selected, counts as the loss; it may be negative, and sums keep the sign.

**Three classes** for each mistake of step 2:
- (c) *depth*: at 4,000,000 nodes our engine plays a move that loses half as much or less. (1,000,000 is reported too.) **Control:** a second search of 250,000 with another hash size; what it "repairs" is chance, not depth.
- (b) *search did not look*: not (c), but a search of 1,000,000 after each of the two moves puts the better one ahead.
- (a) *value wrong*: neither. The misjudged position is the one, of the two after the moves, where our value lies further from the judges'.

**Causes.** Two outcomes: the loss of the move, and the error of the value (our 250,000-node value less the judges', squared, in expected score) at every sampled turn. Groups come from
1. written concepts, computed for both sides, busy defenders among them;
2. trees and sparse regressions fitted on the exploratory part;
3. clusters on the net's own 1,024 inner numbers;
4. alterations: one piece is moved a step, both engines look again; which pieces, if moved, make the error vanish, compared with the other pieces of the same position;
5. reading 60 or more positions.

**A busy defender** is a piece that (i) is pinned to its king or to a dearer piece and guards something that is attacked, or (ii) is the only guard of two or more attacked pieces, or of one attacked piece and a square where its loss would allow a check winning material or mate next to the king
(simplified to: the only guard of one attacked piece and the only guard, king aside, of a square beside its king that the enemy attacks). Counted in two ways: *present* on the board, and *used*: the judge's main line takes, within six plies, something that a busy piece guarded.

**A group is real** if on the set-aside openings its error exceeds that of matched turns (same quarter of material, same closeness to equality, same number of captures on offer: 4 x 3 x 2 cells), 95% interval by opening line, corrected for the number of groups tested (Holm).
**Excess share** = (error in the group less what the matched turns would have) / all error. The plain share is given beside it; a feature that is everywhere has a large plain share and means nothing.
- **Worth building for:** excess share of 10% or more, lower end over 5%. Under 3%: no cause. Between: noted.
- **Controls:** the same labels shuffled within the cells must give nothing; a planted group (error added so that an odd combination of features holds 5% of all error) must be found by steps 2 and 3 on the exploratory part and confirmed.
- "No group holds more than a few percent" is an answer.

**Could the net express it?** Today's net adds up piece placements by king zone and attack relations between pairs, then a small head. It cannot tie two relations to the same piece, and has no notion of routes, plans or fortresses.

**Machine.** One small server, at most 10 hours.

**Added 31 Dec 10:40 UTC, after the exploratory part's value errors and before any set-aside turn was looked at:**
- *Second, larger check of the value.* 31,446 positions inside our search trees with values of both judges (`net-gain-1229`) and of our 5,000-node search with the same net (`value-ceiling-1230`), openings from another book. Nobody has sorted these by the groups below. Same cells, same formula, interval by opening. These are positions a search visits, many of them odd, so a group must hold on the set-aside turns or here with the same sign in the other.
- *Judges' noise.* A quarter of the squared error is the judges disagreeing with one another. Beside the square stands the product (ours - judge 1) x (ours - judge 2), which such noise does not raise.
- *Tested on the set-aside part:* the groups with z of 2 or more on the exploratory part (`confirm.py` picks them), the three busy-defender groups and the pins whatever their z, and the planted group. Holm over all of these.

**Added 31 Dec 12:30 UTC, after the set-aside results:** two checks of the far passed pawn, both after the fact. (1) *Is it only that such positions are hard for everybody?* The same excess for the disagreement of the two judges. (2) *Would facts about the pawn's path help the net?*
Eleven facts for each side's furthest passed pawn (steps to go, squares ahead occupied, attacked and guarded, kings' distances, rook behind) in small trees that foretell the signed error of our value, by opening out of fold, against the same trees with piece counts and the ordinary concepts only, and with the path facts shuffled.
Worth a net: 2% or more of the squared error beyond the ordinary concepts, lower end over 0. A planted fact (error + 3 hundredths where the pawn's path is free of attack) must be found.
