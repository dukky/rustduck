# Plain extra lanes in the engine (2 January 2027, branch `lanes-engine-0102`)

The form that passed at 400 million positions (`lanes128x3h`, branch `table-tree-0101`,
`docs/table-tree-study-2027-01-02.md`, sections H to K), in the engine of `pawn-pairs-engine-0102`.
**Nothing is merged or queued. No net with lanes beside the full net's inputs exists yet.**

## What is computed (`src/lanes.rs`)

For each side: a bias and one row of 256 numbers for every man (own or enemy, kind, square as that side sees it; no king
buckets), 128 codes `clip(a) * clip(1/2 + g)`, and `U` of the output bucket and side (to move, other) from the codes of
both sides into the 16 sums of the head's first layer, before their activation.

16 bits throughout. The trained values at 400 million reach 2.08 in the rows and 0.54 in `U`; 8-bit rows would need steps
of 1/64, against a median size of 0.15, and were not tried. With trained tables the engine's whole numbers are off the
floats by 0.0017 rms (at most 0.011) in sums of 1.4 rms.

**Updates:** the sums are kept by side and by the half of the board its king is on, with the bitboards they were worked
out from; an evaluation applies the rows of the men that differ. No hooks in make or undo. About 4.4 rows a side and
evaluation in `bench 13`. Nodes that are not evaluated cost nothing.

## The file

`scripts/lanes_pack.py NET TREE OUT [--rel net/rel.bin]` appends the block to the joined net file, which
`make EVALFILE=` takes. A build whose embedded net has no block has none of the code (`lanes::ON`) and refuses a net with
one.

## Tests (`cargo test lanes::`)

Sums and values against a definition written apart (a board of characters, plain loops) over random games with
captures, en passant, promotions, castling, kings across the middle, moves taken back and positions passed over, and
whole evaluations against fresh states; kernels against plain loops; damaged and oversized blocks refused; weights of
zero change no value. Run on ARM (NEON) and, under Rosetta, x86 AVX2. **AVX-512 has not been run.**
`against_floats` (ignored by default) compares a trained `.tree` with the floats.

## Price in time

**AVX2, measured: 19.5% more time a node [18.6, 19.9]** (an idle Broadwell server, one core, `bench 13`, one tree of
1,039,898 nodes, 20 rounds in random order against pawn-pairs rows of zeros; identical copy +0.5% [-1.9, +4.9]).
Over the bar of 7%.

| Build | Time over the base |
|---|---|
| lanes | +19.5% [18.6, 19.9] |
| leaving out pairs of zero codes (`LANES_SPARSE=1`) | +24.9% [22.9, 26.8]: worse |
| stopped after the rows | +13.5% [10.8, 15.4]; again +12.3% [10.6, 15.2] |
| stopped after the codes | +14.6% [12.7, 16.8] |

So about 13% is the rows and their bookkeeping, 1% the codes, 5% the way into the head. Further builds (10 to 12
rounds, not committed, copy -1% to +2% with wide intervals):

| Rows only, variant | Time over the base |
|---|---|
| hook alone (nothing worked out) | +1.4% [0, 6.8] |
| bitboard comparison and list of rows, no rows added | +7.6% [4.2, 11.0] |
| adding 128 of the 256 sums (the rows of 64 lanes) | +8.1% [6.7, 9.9] |
| adding 64 of the 256 sums (32 lanes) | +8.7% [6.3, 11.1]; again +9.5% [4.1, 12.6] |
| rows of bytes, widened as they are added | +14.0% [9.4, 14.7]: no saving |

**The largest single part is finding which men changed**, not the numbers: 12 bitboards a side with branches the CPU
cannot guess. Untried: compare the 64 squares with those of the last evaluation in one vector instruction (the relation
inputs already keep the squares as 64 bytes) and write the list without branches.

On paper, from the above, without and (guessed) with that change: 128 lanes 19.5% / about 14%; 64 lanes about 12% /
about 7%; 32 lanes about 10% / about 5%. The narrower forms also need their own training to show what they gain.

On the Mac (NEON, load about 5) it was 20 to 25%; per evaluation about 105 ns into the head (250 ns before each addition
stopped waiting for the one before), 100 ns rows, 25 ns codes. `research/lanes-0102/price.sh TREE` repeats the first
table. AVX-512 has not been run or timed.
