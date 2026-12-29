Fixed 29 Dec 2026, 09:40 UTC, before any result.
STEP 1 (cause). 1M nodes in all, fresh tables, today's main (new net) as the only engine and as the judge (1 thread, 5M nodes after the move).
Arms: one thread; 8 real threads; 8 threads that run one at a time on one core in slices of 256 nodes; the same in slices of 4096 nodes.
Loss = chosen move's loss of expected score minus the one-thread arm's; 95% intervals by opening line.
Positions: pos2 of team-cores-1228, first half; the second half only if the verdict is unclear.
GO if the 256-node slices lose at least half of what real threads lose (point estimate) and their loss is clear of zero.
STOP if they lose less than half. Real threads must themselves lose, clear of zero (else the set is too small: second half).
Must say no: one thread again after a neutral disturbance (Hash 65 instead of 64 MB: other table slots).
STEP 3 (judge). At equal TIME, 8 threads against today's 8 threads: at least a quarter of the loss won back with the interval above zero,
on a first set; the chosen form once more on fresh positions; then in games 8 against 8 on the clock.
Controls: today against itself; planted effect: today with 1.3 times the time.

Correction, 29 Dec, 10:35 UTC (outside audit): the Hash 65 arm was no control, the table size is rounded down to a power of two and the arm repeated the baseline.
Another Zobrist seed is none either: with 1M nodes in 64 MB hardly any two positions share a bucket, node counts stay the same to within one.
The control is now one thread with -1, 0 or +1 centipawn added to every net evaluation, fixed by position and seed (seeds 1 and 2): the tree is another one, the strength is not.
Step 1 is read against it: the chance loss is that of the two disturbed arms against the undisturbed one; GO as before, and the slices' loss must also exceed the chance loss, clear of zero.
Step 3 is judged at 110 ms and at 500 ms a move (long set: judge at 15M nodes). Written before any judged result.
