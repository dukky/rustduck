# Facts of pieces: king zone, mobility, loose pieces (an arm at 1/10 scale, 1 January 2027)

392 more inputs beside pawn pairs on 64 columns and the facts of files (`docs/pairs-files.md`). What they are: `src/rel/men.rs`. Why they are tried, all small nets, counts and the floor of their cost: `docs/cheap-inputs-2027-01-01.md` on `cheap-inputs-0101`.
In nets of 256 columns, one seed, they took 2.03% (own held-out set) and 2.20% (val-g13) off the loss of `pf`'s shape; pawn pairs take 1.26% at that width.

## The arm

`pieces-s2`: `pf-s2`'s recipe word for word (data, order, seed 2, steps, rates), plus `king,mob,loose` in `--hot`. **Control: `pf-s2`**, val-g13 0.018757, 0.018376, 0.018159, 0.018098 by epoch. One change, so loss and games read cleanly.
Folder `~/agent-runs/piece-facts` on the desktop; its scripts are `research/piece-facts/run/` here. Engine and trainers: this branch.

## GO, before the card is touched

Set by the coordinator, in the small nets at 256 columns: **the shuffled twin of the three stays near zero, and the second seed keeps more than half of the first one's gain on both sets.** Read as: twin at most a fifth of the arm's gain on each set (0.4); seed 2 at least 1.02 on H and 1.10 on V. Otherwise no start.

## Checks on the card (`check.sh`, in the same turn; no training unless all hold)

1. Facts of pieces off: byte for byte the trainer that made `pf-s2`, with `pf-s2`'s switches, both kernel paths.
2. Forward and backward against the host, both paths, with the new rows.
3. Plain and fast kernels, the other backward kernel, forced catch-ups: the same bytes. **Two runs of the fast path: the same bytes.**
4. Exported rows (`mask.py`): pairs zero beyond column 64 of each half, facts zero within the first 64, **rows of facts that cannot happen zero** (a knight that reaches 9 squares), and at least 70% of the 258 that can happen with weights.
5. The exported net in the engine (AVX-512 and AVX2) against the trainer, 2,000 positions; the joined file as `net_pack.py` makes it.
6. Card against CPU trainer after 24 steps at a high rate: all rows, and pairs, files, pieces by themselves; **and among the values that are not zero, at least 90% of the same sign** (the review of `pairs-files` found the old figure weak, as most values there are zero).
7. Speed, with and without.

## Bars (fixed 19:25 UTC, before the twin, the second seed or anything of this arm was seen)

**Loss** only flags: the usual stop, more than 2% above the control at an epoch's end. Expected on val-g13 at the end: 0.01785 to 0.01795 (0.8 to 1.4% lower; half of the small nets' gain is a guess, as wide nets know part of it: pawn pairs took 0.53 to 0.74% here against 1.26% there).

**Games:** 4,000 at 100,000 nodes against `pf-s2`, in the same source and the same build shape (`pf-s2` padded with 392 rows of zeros, `pad.py`).

| Result | Then |
|---|---|
| **+10 or more**, lower end above +4 | the speed work (rows of differences, shared unions, no second pass over the sums), then 10+0.1; a candidate for the full-size net |
| +4 to +10 | a second seed with the speed work going on beside it; both seeds together must be worth more than the measured time after that work, at 1.1 Elo a percent |
| below +4 | the three do not pay at full width even at the floor of their time (4 to 4.5%, about 5 Elo): into the drawer, with the small nets' result beside them |

Time is no condition for the arm or for its first games (owner's rule). Expected: +12 (80% between +3 and +22).
