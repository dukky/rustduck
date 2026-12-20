# Early quiet LMR retry vs. upfront depth, 20 Dec 2026

Base engine d787e791, retry cfe405b5. The alternative gives a quiet one
ply back upfront when its initial rounded reduction is at least two,
its move rank is at most eight, remaining depth is 6–12, and the child's
already-available static eval is within 25 points of alpha or better
from the parent's perspective. The retry reads the reduced search score
and tries one extra ply only on a narrow fail-low. Each arm disables
the other rule. The main and duplicate arms disable both.

Run from the repository root on x86-64 with AVX2:

```sh
RUSTFLAGS="-C target-cpu=native" cargo build --release --features tune
python3 scripts/diag/lmr_upfront.py --workers 3 > results.jsonl
```

The [raw rows](lmr-upfront-2026-12-20.jsonl) contain 48 positions, two
per opening line. Each opening is extended by the base engine with
seeded 3.5k–12k node searches, taking roots after 20 and 36 extra plies.
Trials are interleaved at 50k and 200k nodes, with one thread, 16 MiB
hash and a fresh UCI game. The duplicate matched every move, score,
depth and reported node count. Deeper base-engine searches agreed at
400k and 800k on 41 roots. Changed moves are individually searched at
150k and 300k; a clear preference requires a margin of 20 engine score
points in the same direction at both budgets, with mate scores ordered
ahead of ordinary scores.

| Nodes | Arm | Agreement on the 41 stable roots | Moves changed vs. main | Clearly better / worse vs. main |
| ---: | --- | ---: | ---: | ---: |
| 50k | main | 33 | 0 | — |
| 50k | retry | 33 | 5 | 1 / 1 |
| 50k | upfront | 33 | 3 | 0 / 0 |
| 200k | main | 39 | 0 | — |
| 200k | retry | 34 | 8 | 0 / 2 |
| 200k | upfront | 36 | 8 | 0 / 1 |

The clear preferences within each budget came from different openings.
These are move-choice diagnostics from one engine judging its own
positions. The roots are clustered by opening, and score agreement
can favor the baseline search. Only games can establish a strength gain.

Default bench for this diagnostic branch (retry on and upfront off) is
118896. Main and upfront-only are 121535 and 124187 respectively; evalhash
is 1ccf2ef0d3778df2 throughout. Release tests, tuned compile, perft and
selftest passed. Park upfront on this evidence. The already queued retry
gets a game verdict.
