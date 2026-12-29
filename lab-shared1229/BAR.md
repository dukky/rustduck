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
