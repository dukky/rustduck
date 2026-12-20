# Quiet history and search depth, 20 December

Current main d787e791 gives a previously searched quiet move the same
history penalty after a later quiet cutoff whether the earlier move failed
low at reduced depth or was searched to normal depth. The hypothesis is
that less evidence should carry a smaller penalty. This diagnostic keeps
the successful move's bonus unchanged. It applies the same multiplier to
quiet, continuation and (if active) pawn history maluses. A reduced move
that gets a full re-search belongs to the normal-depth group.

## Equal-node screen

Agreement with the unchanged engine's 500,000-node best move, by budget.
Each column counts roots. Development and holdout splits were inherited
from the reduced-quiet probe set. Every search started with cleared history
and hash, one thread, Hash 16, book off. All 110 duplicated controls matched
on best move, completed depth, score and nodes. The unmodified settings
also matched bench 121535 and evalhash 1ccf2ef0d3778df2.

| Reduced-only / other penalty | Dev 25k / 34 | Held 25k / 21 | Dev 100k / 34 | Held 100k / 21 |
|---|---:|---:|---:|---:|
| 100% / 100% | 21 | 11 | 23 | 13 |
| 50% / 100% | 22 | 12 | 27 | 12 |
| 150% / 100% | 20 | 12 | 27 | 10 |
| 100% / 50% | 21 | 10 | 24 | 10 |

The lighter reduced-only penalty gained one agreement and lost none on
held-out roots at 25k. At 100k it gained one and lost two. Both opposite
adjustments reached 27/34 on the development set at 100k. That makes the
apparent direction unreliable. This sample includes selected historical
misses, the same roots appear at both budgets, and a deeper search with
the default engine can favor its own choices. There is no Elo estimate.
Keep this branch for research. Before a strength test, measure how often
penalized moves later cause a cutoff on independent game positions.

## Reproduction

Run on this branch from the repository root with the diagnostic ref fetched.
The runner emits each result as move, last completed depth, score type,
score and nodes at that completed depth. The archived JSONL has the raw rows.

```sh
git show d574cb54:docs/archive/probe-all-1220.jsonl > /tmp/rd-roots.jsonl
RUSTFLAGS="-C target-cpu=native" cargo build --release --features tune
python3 scripts/diag/history_penalty.py /tmp/rd-roots.jsonl --workers 3
```

## Related candidate

Separate branch `lmr-close-retry` (cfe405b5) retries early quiet moves
within 25 of alpha after reductions of two or more plies, at remaining
depths 6–12. In the earlier development sample, one-ply reductions alone
accounted for 206,067 of 266,508 weighted extra probe nodes. Excluding
them limits the cost. The restriction was chosen after inspecting the
data, so the previous holdout is exploratory for this variant. The queue
accepted the request for stcm with LTC verification on success. The bench
is 118896, reverting to 121535 when LmrRetryMargin is zero. Four depth-7
smoke games reached the ply limit. No strength conclusion follows.
