# One shared tree for eight threads: state

parked 29 Dec 15:10 UTC, ceiling runs of step 3b unfinished

Losses are in hundredths of a point of expected score a move, 95% intervals by opening line; more is worse. Set 2a: 3,981 positions, 1,349 lines. Bars and corrections: BAR.md.

## Step 1, the cause: go
1M nodes in all, against one thread, judge 5M nodes.

| Arm | Loss | Moves differ |
|---|---|---|
| one thread, evaluation +-1 centipawn, seed 1 | -0.019 [-0.055, +0.018] | 17% |
| the same, seed 2 | +0.018 [-0.025, +0.059] | 19% |
| 8 real threads | +0.160 [+0.112, +0.209] | 21% |
| 8 searches in slices of 256 nodes on one core | +0.166 [+0.120, +0.216] | 21% |

Slices against real threads: +0.006 [-0.041, +0.056]. The loss comes from the scheme, not from timing or memory. (Hash 65 and another Zobrist seed are no controls: they leave the tree as it is.)

## Correction: low overlap proves nothing
Share of positions at depth 8 or more that are also in the one-thread tree (150 positions, build and net of team-cores-1228): a disturbed one-thread search 19% [18, 20], 8 threads 33% [31, 35].
"The rest of the work goes to less useful positions" does not follow from overlap. That 8 threads visit about half as many positions at depth 8 or more stands (5,632 against 10,656).

## Step 2, the form
src/search_shared.rs, option SharedTree, off by default; bench 109426 unchanged. With a team of one (TreeSolo) the split code gave the scores and node counts of the plain search on 12 of 12 positions.
Stress test (100 s, machine busy): 2,182 searches, no illegal move, no hang; median 2 ms after stop, worst 190 ms. The 60 "wrong" results it reported were one position whose expected mate distance was wrong in the test, since corrected; not run again yet.
Time to depth 18 from fresh tables, 60 positions: one thread 726 ms, today's 8 threads 388, tree 202.

## Step 3, equal time against today's 8 threads: bar not met
| Arm | 110 ms, set 2a | 500 ms, first 1,300 positions (judge 15M nodes) |
|---|---|---|
| shared tree | +0.044 [-0.004, +0.093] | +0.044 [-0.017, +0.103] |
| today again | -0.012 [-0.060, +0.034] | not run |
| today with 1.3 times the time (planted) | -0.031 [-0.078, +0.013] | -0.030 [-0.084, +0.023] |

The planted effect was not found clear of zero, so the test is weak for small gains. The bar was about -0.04, clear of zero.
Nodes in the time, tree against today: about 0.58 at 110 ms, 0.71 at 500 ms.
Same depth (15), against one thread: tree +0.034 [-0.018, +0.086] with 1.42 times the nodes; 2 threads +0.026 [-0.026, +0.078]; disturbed one thread +0.019 [-0.028, +0.065].

## Unfinished
step3b.sh: the 500 ms arms on the rest of set 2a are done but not judged; one thread at 5.05M, 2.65M, 1.13M and 0.465M nodes (what is left to win at longer thinking, and whether the tree is worth its nodes) is under way. No games played, no fresh set used.
