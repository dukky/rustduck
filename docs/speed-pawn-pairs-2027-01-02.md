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
