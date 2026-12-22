# Queen-aware expert routing: sizing before building (21 Dec 2026)

## Rules fixed before any number was seen

Data: `val-g19.bin` (held out, 1,051,838 positions, whole games). Target as in training: 0.5 result + 0.5 score.
Split by game into two halves; every correction is fitted on one half and scored on the other, both ways.
Standard errors are over games. Two nets: the shipped `kb16m-s4` net (what error is left) and its plain
`kb16m` parent, `c4d48286` (which 4-way split helps a net that has no bands yet).

Corrections, both fitted to the squared error on win probability, linearised at the net's output:
- C1: scale and bias per group, a group being the pair (group of the side to move's perspective, group of the other).
- C2: a "linear expert": one extra weight per group, piece, and square, for each perspective. This is the
  first-order version of giving each group its own feature rows. Reported as the gain over the same table
  without groups.

Split q4 (two bands without a faced queen, two with) gets its boundaries from position shares alone, as near
to equal shares as the material values allow.

- **D0, is the proxy valid?** On the plain net, the known-useful splits (e4, s4) must beat a random 4-way split and
  the known-useless one (kb32m's finer king squares) on C2. If not, the proxy decides nothing and nothing is built.
- **D1, main test.** On the plain net, at four groups each, q4 must beat s4 by more than 2 standard errors on C2, and
  by at least a third (real s4 and e4 nets gained ~0.00009 loss at 1/30, the seed gap is ~0.00003, so a smaller
  edge could not be seen in the arms). **Drop if it fails.**
- **D2, are queens special?** On the shipped net, splitting every band by "faces a queen" must be the best, or within
  2 standard errors of the best, among the yes/no splits tried (rooks, minors, own material, pawns). If D1 passes
  and D2 fails, report the better split instead.

Boundaries of q4 from shares (every 4th val-g19 record, before any loss was looked at): no faced queen 0-6 / 8-22
(27.3% / 27.8%), faced queen 9-26 / 28+ (21.6% / 23.3%).

Amendment after the first plain-net run, before any shipped-net number: (1) C2 chose the largest ridge on its grid
(3,000) for every split and lost to no correction, so the grid now runs to 1e6; (2) C1 uses the net's output capped at
+/-3 (1,200 cp), because a few won positions with near-zero slope blew up small groups. Splits, tests and drop rules
are unchanged.
