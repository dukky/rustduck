# Factored pairs (1 January 2027)

Branch `factored-pairs-0101`, from `net-pairs-0101`. The idea is the one in `docs/bets-review-pairs-2027-01-01.md`, "Next architecture experiment"; the nets to compare with are in `docs/net-pairs-2027-01-01.md`.

**Question.** Every pair of men as an input gains 1.6% of held-out loss in a small net, but its table costs 9 to 20% of time. Does a form that only touches the men that moved keep that gain?

## 1. Design and rule (written before any net of this study was trained)

**Form.** Each man (own or enemy, kind, square, as the side sees the board, its king on files a to d) has for each of 64 lanes (32 of each half, the same free columns that the pairs used) two signed numbers a and b. b is zero for pawns, so that pawn with pawn is left out.
With A = sum a, B = sum b, D = sum ab, the lanes get P = (A B - D) x 255/256 before they are clipped. That is the sum over all pairs of (a_i b_j + a_j b_i). `fac2` has two such products a lane, added up.

**In whole numbers, as an engine would hold it:** a and b signed bytes (+-127); d = ab/16 rounded (ab/32 over both products for `fac2`), which keeps every sum of 32 men in 16 bits; P = (sum AB - 16 K D + 128) >> 8, worked out in 32 bits and cut to 16.
One pair can move a lane by 126 of 255, as much as a row of the table could. Every loss reported is that of the rounded net in exactly this arithmetic.

**Start.** a and b random in +-0.03 (+-8 of 127), so that P starts near 2 of 255. The random numbers are a stream of their own: the rest of the net starts as the control does. Step: Adam at the net's rate.

| Arm | What | Extra weights |
|---|---|---|
| `base` | the control again; must give the finished net's numbers | |
| `fac1`, `fac2` | one, two products a lane | 98,304; 196,608 |
| `w288` | 32 more ordinary columns (16 in each half), which are free columns of the same kind | 196,608 (and the head's) |
| `lin1` | the numbers of `fac1` in the same place without the product, P = A + B | 98,304 |

`lin1` can say nothing that the net's own rows cannot say (the factoriser's rows are the same inputs), so it should gain about nothing. It shows that no gain comes from the plumbing. `w288` is the real rival: ordinary lanes with as many weights as `fac2` and twice as many as `fac1` (16 more columns do not fit the trainer's tiles), so it is strict towards `fac1`.
It is no rival at equal time: `fac1` changes 192 sums for each man that moves, `fac2` 320, `w288` 32. That belongs to step 2.

**Recipe:** 256 columns, 100 million positions, one in three of `train3`, seed 1, all as the finished nets. Judged on H, H3 (H without the 1.1% of positions that are in the training data) and V, at the best scale. H and V against the published numbers; H3 for the gain by men.

**Gain to keep** (H / V): control 0.025902 / 0.021743, all pairs without classes 0.025479 / 0.021394: +1.63% / +1.61%.

**Rule.**
- **PASS:** `fac1` or `fac2` keeps at least 70% of that on both H and V (+1.14% / +1.13%), **and** clearly beats the plain control of its size: more gain than `w288` and than `lin1` on both sets, with the 95% interval of the difference on H above zero. Then a second seed of that arm, the control and its plain rival.
- **CLOSED:** both keep under 35% on both sets (+0.57% / +0.56%).
- **Between** (also: 70% kept but no clear win over the plain control): one change of my choice, more lanes or factors on king-relative squares, then decided by the same bars.

**Expected** (guesses): `fac1` keeps 30%, `fac2` 40%. 15% for a pass. Against it: the net already multiplies clipped columns with each other, and 64 products a side stand against 294,528 free rows.

**Doubts known beforehand.** One seed: the intervals speak for the positions, not for the luck of a training. Small nets flatter inputs: the pairs lost a quarter to a third of their gain from 128 to 256 columns.

## 2. Log

- 20:15 UTC, before any net: with the switch off this build and the trainer of `net-pairs-0101` (095d5e01), both built on `madrid`, write the same bytes after 2 million positions of `train3`. The sixteen data files equal those on `nuremberg` by checksum. So the control is the finished net itself (`old:base`), and `base` is not trained again.
- Order set by the coordinator: `fac2`, `fac1`, `w288`. `lin1` is left out: batch loss, slopes and files of the plumbing are covered by the tests. The rule's second half is then the win over `w288` alone.
