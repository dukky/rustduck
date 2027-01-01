# Bet 6: training on the neighbourhood of mistakes (31 December 2026)

Status: rules only, no result yet.

---
# Rules, written before any result

**Idea** ([where search pays](where-search-pays-2026-12-31.md), section "What other fields suggest"): Stockfish's mistakes in endings of five and six pieces lie close together ([study](https://arxiv.org/html/2612.31237v1): a neighbour of a mistake, one piece moved elsewhere, was 46 and 30 times as often a mistake as a neighbour of a non-mistake, at 6,400 nodes; only one step was measured, and no twins).
If ours do so in ordinary positions, a known mistake is a cheap source of many more, and of *twins*: nearly the same position where the move we chose is right. The [challenger](https://github.com/dukky/rustduck/blob/bet-challenger-1231/docs/bet-challenger-2026-12-31.md) steers play towards new mistakes; this bet starts from known ones.

**Engine F:** main 6f4805ab, one thread, tables cleared, 250,000 nodes (the engine and strength of [mistakes by cause](https://github.com/dukky/rustduck/blob/bet-mistakes-1231/docs/mistakes-by-cause-2026-12-31.md)). **Judges:** two outside engines, 100,000 nodes at the root, 200,000 after each named move; their mean expected score. They only judge.

**A mistake** (the same rule for every position here): F's move loses 4 hundredths or more in the screen against the best move named by F or a judge, and 5 or more when both moves get 1,000,000 nodes from each judge.
**Seeds:** the confirmed mistakes of that study at 5 hundredths or more: 338 (197 with 23 men or more = *middle game*, 131 with 13 to 22, 10 with 8 to 12; both last = *endings*).
**Controls:** for each seed one own turn from the same game, 8 plies or more away, on the same side of the 23-men line, nearest in closeness to equality, where F's move loses less than 1 hundredth in the same screen. If the game has none: another game's, same cell of material, closeness and captures.

## Test 1: do mistakes cluster?
Neighbours, made the same way for seeds and controls ("sensible" = within 10 hundredths of the best move by 1,000 nodes of F after each move; an edited board must be legal, without a new check, and within 15 hundredths of the original by 1,000 nodes):

| kind | how many | |
|---|---|---|
| `sib` | 3 | the opponent's last move replaced by another sensible one |
| `two` | 3 | a sensible own move and a sensible answer further on |
| `king`, `pawn`, `pair` | 1, 2, 1 | a king one step; a pawn one step; one man of the same kind taken from each side |
| **near = the ten above** | 10 | the main figure |
| `one` | 1 | one sensible own move further: the *opponent's* decision |
| `far2`, `far4` | 2, 2 | two and four such edits |
| `g1`, `g3`, `g6` | 2 each | own turns 1, 3 and 6 before and after in the same game |
| `same` | 1 | the position itself, move counters and hash size changed |

- **Ratio** = share of mistakes among near neighbours of seeds / the same among those of controls, every seed counting equally; 95% interval by game. By phase, kind and distance.
- **Bar: middle game ratio 3 or more, lower end 2 or more. Under 3: families are rare puzzles; stop and report.** 3 or more with a lower end under 2: unsettled.
- *Must be found:* `same` for seeds, at least ten times the controls' near rate; it is also the ceiling. If not, the instrument is broken. *Must say no:* labels shuffled over families within the phase, and one half of the controls against the other: the interval holds 1.
- Reported: the rate among ordinary turns (the 8,419, weighted); how many neighbours repeat the same wrong and the same better move; the same at 5,000 nodes (the strength of our training games).
- **The rival, query by committee:** in the 8,419 turns, the share of mistakes where F at 5,000 nodes and Rustduck 1.1 at 25,000 choose differently, and where F at 5,000 and at 250,000 do; what one more mistake costs in our own nodes that way and by neighbours. A ratio over 3 that is still dearer than disagreement is no reason for families.

## Test 2: inside and outside
For seeds only, both the seed's wrong move m and better move b are judged in every neighbour where they are legal. *Outside* = m is no worse than b by 1 hundredth or more (a **twin**); *inside* = m loses 3 or more; between: left out.
- **Bar a:** at least 30% of the middle game's mistakes have a twin among their ten near neighbours. And at least 30% have another inside.
- **Does today's net tell them apart?** Within each family, does the net's static preference (value after b less after m) rank inside above outside? Area under the curve over pairs of the same family; beside it the same for F's search and for one judge against the other (what is attainable).
- *Its inner numbers:* a ridge on the difference of the 1,024 numbers the head reads after b and after m, foretelling the judged gap within the family, folds by game. **If both the static area and the ridge's stay under 0.55 (upper ends under 0.60), the net's features do not hold the difference: no training teaches it without new inputs.** Stop there and say so.
  *Planted:* a gap made from one random direction of the inner numbers plus noise of the size seen must be found; *shuffled* gaps must give 0.5.

## Test 3: do families teach? (provisional; settled and committed after test 2, before it runs)
A correction on the frozen net's inner numbers (ridge, and a tiny net), taught by *F's own* deeper searches; finding, making and labelling are all charged in F's nodes. Openings of the 40% set aside in the earlier study only test. Arms, at equal nodes:
families with twins; families without; single mistakes, as many as the families cost; positions chosen by disagreement; ordinary positions. Test: squared error against the judges at positions of mistakes from other games, and at ordinary quiet positions.
- **Bar:** families with twins 5% less error on mistakes than ordinary, lower end above 0; no loss on ordinary quiet positions (lower end above -1%); and better than families without twins, lower end above 0.
- Controls: a planted misunderstanding must be learned; shuffled labels must teach nothing; ordinary positions at four times the cost show how far any data moves this instrument. If by less than 5%: "inconclusive", not "closed".

Only if all three pass: a design for an arm at a tenth of the full scale.

**Machine.** One small server, at most 8 hours with its match worker stopped, restarted by a trap.

**Added 31 December, 20:30 UTC, before any result** (the owner wants fair tests that do not stop an idea for being marginal; this settles what happens between the bars, which stay):
- Test 1: a middle game ratio of 1.5 to 3 is *marginal* and tests 2 and 3 go on. *Closed* only if its upper end is under 1.5 and `same` has shown that the instrument sees.
- Test 2 a: under 30% with twins is closed only if the upper end is under 15%. Test 2 b keeps its stop, because its upper ends are part of it.
- Test 3: *closed* if the upper end of the gain of families over ordinary positions is under 2% and the planted misunderstanding was learned; between that and the bar: marginal, with the sample that would settle it. Whether twins teach is the real question of this bet.
- A small real effect is described as a candidate for the next bundle of net changes. Up to 14 server hours in all.
- **A second, harder control** (after a look at one trial family, whose control was a forced king move in a dead drawn ending): `hard` = another turn of the same game chosen as the control is, not in check, where our five looks (F at 5,000 and 250,000, Rustduck 1.1, both judges) name at least two different moves and F's still loses less than 1 hundredth. Near neighbours only.
  The bar speaks of the ordinary control. The ratio to `hard` says how much of the clustering is about *mistakes* and not about positions that offer a real choice; it is given beside it.
- *Read later in the study's appendix L (20:50 UTC, still before any result):* its authors did train on such finds. A net of the engine Winter, 42 more epochs with up to 40 million found positions an epoch, cut its blunders on unseen finds from 100% to 29 to 44%, by a fifth on 18,000 unselected positions, and gained **+1.9 +-3.7 Elo** in 13,636 games (weakest mixture only).
  So "it learns them" is likely and "it plays better" is the open part. For test 3 this moves the weight from mistakes learned to what happens elsewhere: the positions inside our search trees (10,039 with both judges) are added as a third test set beside mistakes and quiet turns, with the same demand as on quiet turns (lower end above -1%).

**Test 3, settled 1 January 00:20 UTC**, with the families still being judged and nothing read from them (seen: a trial of tests 1 and 3 on 4 families and 36 mistakes, far too small to mean anything, and the [challenger's](https://github.com/dukky/rustduck/blob/bet-challenger-1231/docs/bet-challenger-2026-12-31.md) end: its correction on the inner numbers alone could not learn a planted error).
- *The learner:* the correction sees the 1,024 inner numbers, the board itself (768 piece squares) and the value; mean of a ridge and three small nets (32 wide). Target: F's 25,000-node value less the net's. Boards not in check where F's best move takes nothing, in teaching and testing alike.
- *Source:* own turns of our rating games in training openings. A mistake to teach from: F at 5,000 nodes chooses m, at 50,000 another b, and b is 5 hundredths better by 250,000 nodes after each. Near neighbours as in test 1; where both moves are legal both are labelled; *outside* = m no worse by 1 hundredth or more in F's own eyes, *inside* = worse by 3 or more.
- *Arms:* U units of 25,000 nodes each: half ordinary boards, the same in all arms, half the arm's own: inside and outside rows half and half (`twins`); inside only (`no twins`); both boards of single mistakes at 250,000 nodes (a tenth as many); both moves' boards where F and Rustduck 1.1 differ at 5,000 nodes (`disagreement`); more ordinary ones. U = as large as the scarcer half of the families allows. A quarter in place of half is reported too.
- **Finding and making the families is not charged in the main table: this is the best case for them.** If they fail even so, the charged answer is no as well; if they pass, the charged table decides.
- *Tests:* boards after the wrong and the better move of confirmed mistakes (2 hundredths or more at 1,000,000 nodes) in the 40% of openings set aside; their neighbours; quiet own turns there; positions inside search trees. Intervals by opening. Bars as above. "The instrument sees" = it learns at least a third of a planted 8 hundredths (the mover has a pawn on its 6th or 7th rank) from either set.

**Results of tests 1 and 2, 1 January 04:30 UTC** (`research/bet-clusters-1231/results/`): middle game ratio 2.6 [1.9, 3.9]: *marginal*. Twins near 86 +-5% of the middle game's mistakes: bar a passed. The static value ranks inside above outside with an area of 0.66 [0.62, 0.70], the ridge 0.61 [0.57, 0.66]: no stop. So test 3 runs.
**Its size, fixed now:** the labels come more slowly than thought (about 1,600 mistakes in the planned two and a half hours), so a second block of three hours is added at once, whatever the first shows. "Four times" becomes as many ordinary rows as there are, and its true factor is given.
**Before the fit, 08:10 UTC, only row counts seen:** 8,750 mistakes to teach from. U = 60,000 (the quiet inside rows allow a little over 30,000) is the main form; there all ordinary rows together are only about 1.3 U, so U = 20,000 is run as well for the true four times, and U = 60,000 with a quarter in place of half.
