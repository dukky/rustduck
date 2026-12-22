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

## Result: dropped, nothing built

Gains are reductions in held-out squared error, x1e-6 (the 1/30 seed gap is ~30, real s4/e4 nets gained ~90).

**Plain net, four groups each**

| split | C1 scale+bias | C2 piece-square |
|---|---|---|
| s4 (shipped bands) | +12.6 ± 7.7 | −0.4 ± 0.9 |
| **q4 (queen-aware)** | **+11.7 ± 10.7** | **−0.6 ± 1.0** |
| e4 (total pieces) | +33.8 ± 9.4 | −0.4 ± 0.9 |
| total pawns | +30.1 ± 9.7 | −0.3 ± 0.8 |
| faced rooks | +10.9 ± 10.6 | −0.5 ± 0.9 |
| own material | −0.2 ± 9.0 | −0.2 ± 1.0 |
| faced minors, count / mix | −15.1 ± 10.9 / −6.6 ± 12.1 | +0.2 ± 0.9 / −0.1 ± 1.0 |
| finer king squares | +98.5 ± 26.8 | 0.0 ± 1.1 |
| random | −2.0 ± 0.4 | +0.1 ± 0.4 |

(± is one standard error over games.) q4 minus s4: C1 −0.8 ± 7.6, C2 −0.3 ± 1.6.

- **D0 fails.** C2 does not see the bands that are known to help (s4, e4 = random). C1 is no better a guide: it ranks
  finer king squares first, and kb32m gained nothing in games. This proxy cannot rank routings.
- **D1 fails.** q4 is level with s4.
- **D2 decides nothing.** On the shipped net no yes/no split beats the bands alone by 2 standard errors; faced queen adds −3.0 ± 8.5 on C1
  to the bands. Best: own > faced material, +11.8 ± 9.9.

**Shipped net by band and faced queen** (share of perspectives; bias = predicted minus target win probability of the
perspective, ± one standard error)

| band | faces a queen | share | loss | bias |
|---|---|---|---|---|
| 0 (0-6) | no | 27.2% | 0.01025 | +0.0014 ± 0.0004 |
| 1 (7-15) | no | 22.5% | 0.01303 | −0.0003 ± 0.0004 |
| 1 | yes | 6.0% | 0.01425 | **−0.0052 ± 0.0015** |
| 2 (16-27) | no | 5.3% | 0.02297 | −0.0002 ± 0.0005 |
| 2 | yes | 15.6% | 0.02645 | 0.0000 ± 0.0003 |
| 3 (28+) | yes | 23.3% | 0.03041 | +0.0001 ± 0.0001 |

The bands already separate queens almost completely: band 0 never faces one, band 3 always does. q4 would send only
**11.3%** of perspectives to a different expert. The one visible queen effect, a pessimistic bias in band 1, is worth
about 0.0052² x 6% = 1.6e-6 of loss, a twentieth of the seed gap.

**Use of the 64 blocks** (% of perspectives; columns are king buckets 0-15)

| band | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | .47 | 1.00 | .92 | .69 | .81 | 1.73 | 1.71 | 1.82 | 2.06 | 3.93 | 1.42 | 3.09 | 1.05 | 2.37 | 2.34 | 1.81 |
| 1 | 1.10 | 3.61 | 2.14 | 1.49 | 1.97 | 2.93 | 2.52 | 2.36 | 2.43 | 3.04 | 1.09 | 1.36 | .59 | .59 | .67 | .64 |
| 2 | 1.55 | 7.40 | 2.24 | 3.47 | 1.40 | 1.79 | 1.27 | .99 | .45 | .29 | .05 | .03 | .01 | .00 | .01 | .00 |
| 3 | .52 | 6.09 | 1.36 | 13.78 | .23 | .33 | .62 | .30 | .03 | .03 | .00 | .00 | .00 | .00 | .00 | .00 |

Fourteen blocks are each used by under 0.1% of perspectives, together under 0.2%: bands 2 and 3 with the king on its
third rank or beyond. That space is free for review section 3C (king buckets per band).

## Limits

- val-g19 was played and labelled by the plain net's own engine, which favours that net (0.018936 against the shipped
  net's 0.019015). Compare splits within a net, not the two nets.
- A failed proxy is not proof that routing cannot matter; only trained arms could show that. The 11.3% overlap
  figure is what makes a large effect unlikely.
- Not measured: band changes per node under q4, and T80 positions (val-g19 is self-play only).
