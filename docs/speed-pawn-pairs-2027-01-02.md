# Speed of the engine with attack inputs and pawn pairs (2 January 2027)

Start: ab7bcf44 (full net with attack inputs and pawn pairs embedded, bench 141727). Play must stay exactly the same.

## Where the time goes

Broadwell server (AVX2), software clock sampling, 13 bench positions at 250,000 nodes each in one engine. Shares of samples; self time with inlined code.

| Part | Share | Floor, roughly |
|---|---|---|
| Update of the accumulators and activation (one kernel) | 15% | arithmetic plus 2 KB of accumulator per side written |
| Relation rows added (`rel::sum256`) | 13% | about 3% by operation count; the rest is waiting for rows |
| Relations found and listed (`State::update`, `differences`) | 10% | done in earlier rounds |
| Head (`l1_rest`, forward) | 9% | sparse already |
| Refreshes | 5% | closed 27 December: king layout |
| Pawn pairs (look-up, new structures, their rows) | 5% | finding: one key compare; adding is free (`docs/pawn-pairs-speed.md`) |
| `evaluate_board` itself, nearly all requests of feature rows | 4% | |
| Search, move generation, move choice, make/undo, exchanges | 34% | no single part above search's own 15% |
| Start-up (net decode, kernel) | 3% | outside play |

## What is left, by possible gain times odds (written before trying)

| | Change | Hoped | Odds |
|---|---|---|---|
| 1 | Kernels test per vector whether there is a part to add; with pawn pairs there always is (x86 null check; NEON range checks every 16 lanes) | 0.3-1% | 70% |
| 2 | A changed pawn structure: 32 requests in a row for its sums (about 1.5% of samples sit on them; a Broadwell core waits for 10 lines at once). Fewer lines, another hint, or none | 0.5% | 35% |
| 3 | A new pawn structure: whole rows requested just before they are added. In steps on Broadwell, as for relations | 0.3% | 25% |
| 4 | Neuron order refitted (84.3 against 85.7 nonzero chunks): same values, less work in the first layer. Needs the net file rewritten | 0.1% | 50% |

Not listed because earlier rounds closed them and the profile shows nothing new: finding relations, refreshes, feature-row requests, move choice, exchanges, table layouts of the pawn pairs.

## The big parts: how much work, and how much of it is needed

Counted with a throwaway build (same search; `bench 16`, 3.91 M nodes), shares from the sampling above.

### Relations, 23% together

| Per node | Number |
|---|---|
| positions whose relations are worked out | 0.61 (0.59 evaluated, 0.026 for their children's sake; 96% of those are used) |
| rows per such update, both sides | 9.9 subtracted, 8.2 added |
| rows per node, 512 bytes each | 11.1 (89 cache lines) |
| rows that cancel within one update | 0 |
| rows subtracted that the base's own update had added | 36% (a move takes back what the one before made: real changes) |
| rows added that the base's own update had subtracted | 7% |
| best of the other bases instead (oracle) | 2.9% fewer rows; with the ply two below too, 4.3% |
| base one ply below | 83% (two: 9%, more: 8%) |
| added rows used again within the last 32 / 128 / 512 / 4,096 additions | 9 / 29 / 56 / 85% |

- **Adding.** AVX2: 16 vectors a row, about 64 operations with the byte split, 18 rows: about 300 cycles of shifts (one port on Broadwell). That is about 3% of the time against 13% measured; the difference is waiting: 512
  rows are the whole L2 of a Broadwell, so about half of all added rows or more come from L3 or memory. Every row added is needed. **Closed unless the net gets fewer or narrower relations.**
- **Finding.** 10% of the time for 18 rows listed an update. No clean floor; earlier rounds went through it. Not split further.
- **Rows not needed:** an oracle choice of base saves 3 to 4% of rows, under 0.5% of time before paying for the choice. **Closed.**

### Updates, refreshes and activation, 20%

| Per node | Number |
|---|---|
| evaluation look-ups / computed | 1.12 / 0.60 (47% served by the cache) |
| evaluations of a position already computed in this search | 0.3% of computed |
| accumulator updates of one side | 1.21 ordinary, 0.12 refreshes of 7.0 rows |
| of those, for positions that are never evaluated themselves | 11% (ancestors a child starts from; nothing else is computed without an evaluation) |
| such ancestors that serve one descendant only | 60% |

Updates are lazy already. Folding a single-use ancestor into its child would save at most some 0.5%, and when it is computed nobody knows whether a second child comes. **Closed.**

### Search and moves, 34%

| Part | Share of all | Misses |
|---|---|---|
| search body without the hash | about 10.5% | no other line above 0.7% |
| move choice (scores, picking) | 5.5% | histories, spread |
| transposition table: the request for the child's bucket, and the probe | 4.3% + | one line a node from memory. Already asked for before the move is made; the request itself waits for the address (a virtual server, 2 MB pages in use) |
| quiescence body | 3.4% | |
| move generation | 2.8% | |
| make and unmake | 2.6% | |

Nothing here is work that could be left out; the one large miss is needed and already requested early. **Closed for this round.**

## Tried

Time a node; negative is faster. Same tree in every arm, fresh copy of each file a run, an identical copy as control, 95% intervals.

| Change | Broadwell server (AVX2) | Zen 5 server (AVX-512) | Apple M3 | Verdict |
|---|---|---|---|---|
| 1, x86: no null check of the added part | -0.66 [-1.04, -0.28], control -0.15 | -0.25 [-1.04, +0.53], control +0.07 | | kept |
| 1, NEON: the part chosen once per 64 lanes | | | -1.52 [-1.96, -1.09], control +0.17 | kept |
| 2, no request for a structure's sums | +0.9 [+0.3, +1.5] | +2.0 [+1.0, +3.0] | | worse |
| 2, every other line | +0.5 [-0.1, +1.2] | +0.6 [-0.3, +1.5] | | no gain |
| 2, into all cache levels | +0.2 [-0.3, +0.7] | +0.3 [-0.8, +1.3] | | no gain |
| 3, no request for a new structure's rows | +0.1 [-0.4, +0.7] (control +0.4) | | | no gain |
| 3, its rows requested in steps, as for relations | +0.1 [-0.4, +0.6] | | | no gain |
| 4, neuron order refit | not tried | | | 0.1% at most, needs the net rewritten |

In rows 2 and 3 the base is the build with change 1. The instruction count behind change 1: each 512-bit update kernel lost 8 tests and 20 to 40 instructions, each AVX2 one 24 tests.

## Total, built again from scratch (ab7bcf44 against d78cd84a, the same code as this branch's head)

Two code arrangements: A as built, B with every function aligned to 64 bytes (`-C llvm-args=-align-all-functions=6`).

| Machine | A | B | Controls |
|---|---|---|---|
| Broadwell server (AVX2), 200 rounds | -0.58 [-0.93, -0.22] | -0.73 [-1.11, -0.34] | -0.08, -0.09 |
| Apple M3 (NEON), 60 rounds | -0.95 [-1.66, -0.40] | about -1.0 (newB -0.49 against baseB +0.51) | +0.19 |
| Zen 5 server, AVX-512, 300 rounds | -0.18 [-0.89, +0.60] | -0.02 | +0.09 |
| Zen 5 server, AVX2 only, 250 rounds | -0.18 [-0.87, +0.52] | +0.16 | +0.18 |

Bench 141727 and both evaluation hashes as at the start on NEON, AVX2, AVX-512 and `RUSTDUCK_NO_AVX512=1`. All unit tests pass on ARM and x86 (AVX2), perft and selftest 200 on ARM.

**So: about 0.65% on an older Intel server, about 1% on Apple silicon, nothing measurable on Zen 5. No other change found.**
