# Our mistakes sorted by cause (31 December 2026)

## Answer
**No single kind of misunderstanding holds a large, confirmed part of what we lose. Most of the loss is depth: about 80% [74, 86] of it is at least halved with 16 times the nodes.** The part that stays (about a fifth) divides evenly between "the value was wrong" and "the search did not look".
Pinned, overloaded or otherwise busy defenders are on the board in 18% of turns and 26% of the loss; beyond matched turns that is +8.5% [-2.1, +20.7], not clear of zero. Nothing here meets the bar for building.

8,419 of 698,291 turns, weighted back; 1,064 screened mistakes, of which the deeper judgement confirms 737; 1,064 hold 92% of a loss of 0.42 hundredths a turn. 3.2 server-hours.

### Three classes
| | mistakes | part of the loss, as measured | scaled to 100 |
|---|---|---|---|
| depth: gone, or halved, at 4M nodes | 540 | 88.8 [82.8, 94.8] | 80 |
| the search did not look: ranks the two rightly after a forced look at both | 90 | 11.0 [7.5, 15.2] | 10 |
| value wrong even then | 107 | 11.7 [7.5, 17.3] | 10 |
| judges take it back at 1M nodes (noise of the screen, negative) | 327 | -11.5 [-15.6, -8.2] | - |

- At 1M nodes 57% [49, 65] is halved, at 4M 80%. A rating game has roughly 2 to 3M a move by our estimate, so for real games the last fifth matters most and the 80% is partly already cured.
- **The chance control as written was void:** another hash size plays the same move every time (100% of the loss). Replaced after the fact by 300,000 nodes: 83% still the same bad move and 13% the better one, against 16% and 65% at 4M. So the cure is depth, not chance.
- A forced look of 1M nodes at each of the two moves ranks them rightly for 81% of the loss. Our own move was overrated (56%) somewhat more often than the better one underrated (44%).

### Groups
Excess = beyond turns matched for material, closeness and captures. Loss = step 2, all turns; value = squared error on the set-aside turns and at 10,039 tree positions.

| group | turns | share of the loss | excess loss | excess value error, set aside | tree | left at 16x, excess |
|---|---|---|---|---|---|---|
| passed pawn (any) | 35% | 35% | +1 [-16, +18] | **+14.1 [+5.3, +22.9]**, Holm p 0.026 | **+22.7 [+16.8, +28.3]** | +22 [-2, +45] |
| passed pawn on its 5th rank or further | 19% | 22% | +3 [-9, +16] | +8.0 [+2.0, +14.2], p 0.19 | **+18.0 [+13.7, +22.7]** | +29 [+10, +49] |
| weak squares round the opponent's king | 41% | 32% | -2 [-26, +22] | +8.6 [+0.1, +17.4], p 0.87 | **+12.0 [+7.1, +17.4]** | +29 [+6, +48] |
| uneven material (exchange, queen for pieces ...) | 10% | 22% | +12 [+2, +23] | +3.6 [-1.7, +9.0], p 1 | +4.2 [+1.6, +6.9] | +16 [-1, +36] |
| pawn tension (2+ captures between pawns) | 16% | 26% | +10 [-1, +22] | not tested (z 1.2) | - | -3 [-9, +6] |
| pinned pieces | 26% | 34% | +7 [-10, +26] | -1.3 [-7.7, +4.2] | +10.5 [+5.9, +15.2] | -5 [-18, +10] |
| **busy defenders, on the board** | 18% | 26% | +8.5 [-2.1, +20.7] | +1.7 [-3.1, +6.5], p 1 | +6.1 [+2.2, +9.8] | +8 [-11, +28] |
| busy defenders, two or more | 2% | 4% | +2.0 [-0.8, +5.5] | -0.5 [-1.1, -0.1] | +0.5 [-0.3, +1.5] | +2 [-2, +7] |
| busy defenders, used in the judge's line | 4% | 4% | 0.0 [-3.3, +5.5] | +0.4 [-1.8, +2.6] | - | -2 [-4, +2] |

- **The passed pawn meets the bar on the value (over 10%, lower end over 5%) and still is not a cause to build for:** (1) it costs no extra score on the move, +0.2 [-9.7, +9.2] in the screen on the set-aside turns and -10.5 [-30.9, +10.5] in step 2; (2) the two judges disagree with *each other* there as much (excess of their disagreement +14.4 +-5.6 on turns, +23.0 +-7.7 in the tree):
  such positions are hard for every engine; (3) the error has no direction (mean under 1.3 hundredths either way); (4) facts about the pawn's path (steps, squares ahead attacked or guarded, kings' distances, rook behind) foretell nothing of it: -0.1% [-0.4, +0.1] of the squared error, bar 2%.
- Weak king squares: here the judges disagree less (+4.8 +-5.3 against our +12.3 +-6.3 on all turns), so this is the likeliest to be ours alone; not confirmed on the set-aside turns.
- Busy pieces were used within six plies of either move in 7.4 +-2.8% of mistakes (12.4 +-6.3% of their loss) against 2.1 +-2.8% of 109 small differences: a hint that they matter for finding moves, with a tiny control and lines that are forcing in mistakes anyway. Fair ceiling: about a tenth of the loss.
- **What the data proposed by itself:** the size of the error beyond the cells cannot be foretold from 115 concepts (-1.6% [-3.7, +0.1] out of fold); its signed part a little (4.3% [2.5, 6.1]). Of the splits found on the exploratory part none passed on the set-aside turns: the exchange came nearest (+4.4 [+0.9, +8.4], Holm p 0.36); bare endings without progress and material ahead with a storm vanished. None of 14 clusters of the net's inner numbers held.
- **Moving one piece a step** (153 bad, 236 good positions): in the bad ones some piece removes nearly all of the error (median 93%), but it is no particular kind: busy defender +1.4 +-3.8, pinned +1.8 +-3.8, far passed pawn -0.2 +-2.1 hundredths more than the other pieces.

### Reading 66 mistakes (exploratory part; one reader, a language model, labels not blind)
| what was not seen | count | part of their loss |
|---|---|---|
| a short forcing answer to our own move (check, piece offer, invasion) | 11 | 32% |
| a slow regrouping or king walk was better than the active or neutral move | 20 | 22% |
| when to open, close or trade (pawn break, recapture) | 14 | 17% |
| king safety: a pawn move or a queen trip loosened it, or the attack was let go | 14 | 16% |
| passed pawn or king route in an ending | 7 | 13% |

These are kinds of moves, not missing facts on a board; I have not tested them on set-aside games and they must not be quoted as groups.

### Could today's net express it?
Passed pawns: the pawn's own placement yes, whether it can be stopped in time no; a new input would be the state of the path, and the check above says it would not pay. King squares: only through pairs of pieces, not empty squares; input: attacked and unguarded empty squares by the king. Uneven material: yes, by its head; more data. Busy defenders: no; piece states (two relations tied to one piece).

### Controls
- Shuffled labels: 6 of 88 outside 1.96 errors, largest 12.3% (wide groups on the exploratory part are that noisy). Planted group (2.8% of turns, 5% of the error): half of it (one side's knight) came third of the pairs proposed, and the whole was confirmed on the set-aside turns, +5.7 [+3.5, +7.9]. A partial pass.
- The planted path fact was only 1.1% of the squared error; +0.5% [0.0, 0.9] of it was found. The path test sees large effects, not small ones.

### Doubts
1. Loss is rare and heavy-tailed: on loss alone, groups under roughly 10 to 20% excess cannot be seen. "Not shown" is not "absent".
2. We search 250,000 nodes; the games had about ten times that. The leftover at 4M is only 197 mistakes; the two bold figures there (far passed pawn, king squares) were read after the fact, uncorrected.
3. Judges of 1M nodes are fallible: about a quarter of the value error is their mutual disagreement.
4. Turns come mostly from games of versions before today's net; repetitions and the clock were left out, so time trouble was not measured.
5. "Busy" is one written rule; a learned notion of a piece's state could be wider.

### What follows
I would not build for any of these groups. For piece states this study is a mild warning, not a refutation: the gain must come from general accuracy, not from repairing busy defenders. My odds that the first test of it gives 20 Elo or more: 10%. If a group must be chosen: attacked empty squares round the king as extra inputs, 7% for 10 Elo.
The larger hint is elsewhere: for four fifths of the loss the value is right once the move is looked at, and the trouble is reaching it. Known ceilings (perfect reductions +94, none of it captured) say how hard that is.

Raw data: `bet-mistakes-1231-data.tgz` in the laptop's data folder; outputs in `research/bet-mistakes-1231/results/`.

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
- *Second, larger check of the value.* 31,446 rows (10,039 different positions in range) inside our search trees with values of both judges (`net-gain-1229`) and of our 5,000-node search with the same net (`value-ceiling-1230`), openings from another book. Nobody has sorted these by the groups below. Same cells, same formula, interval by opening. These are positions a search visits, many of them odd, so a group must hold on the set-aside turns or here with the same sign in the other.
- *Judges' noise.* A quarter of the squared error is the judges disagreeing with one another. Beside the square stands the product (ours - judge 1) x (ours - judge 2), which such noise does not raise.
- *Tested on the set-aside part:* the groups with z of 2 or more on the exploratory part (`confirm.py` picks them), the three busy-defender groups and the pins whatever their z, and the planted group. Holm over all of these.

**Added 31 Dec 12:30 UTC, after the set-aside results:** two checks of the far passed pawn, both after the fact. (1) *Is it only that such positions are hard for everybody?* The same excess for the disagreement of the two judges. (2) *Would facts about the pawn's path help the net?*
Eleven facts for each side's furthest passed pawn (steps to go, squares ahead occupied, attacked and guarded, kings' distances, rook behind) in small trees that foretell the signed error of our value, by opening out of fold, against the same trees with piece counts and the ordinary concepts only, and with the path facts shuffled.
Worth a net: 2% or more of the squared error beyond the ordinary concepts, lower end over 0. A planted fact (error + 3 hundredths where the pawn's path is free of attack) must be found.
