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

**Updates:** each ply of the accumulator stack has both sides' sums, worked out from the record of its move (the same
2 to 4 places the accumulator uses) when an evaluation needs them; the rows are requested with the accumulator's. Only a
king that crosses the middle starts a side again, from the sums last seen on that half and the men that differ. (The
first form compared bitboards at every evaluation and cost 19.5%, below.) Nothing in the trained form stands in the way:
a row depends on man, side's view and mirroring alone. One table for both sides' rows side by side would not help: which
two rows go together changes with the two mirrorings.

**Into the head** stays a dense step of its own. The trained form does not fit the first layer's sparse 8-bit path:
codes are signed and in floats, and codes in steps of 1/127 with `U` in steps of 1/64 are off the floats by 0.019 rms
(at most 0.10) in the head's sums, against 0.0017 now. A form for that path would be trained with codes clipped to 0 to 1
and with `U` rounded to 1/64.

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

**Form of 2 January, evening (sums per ply).** Floor on paper for AVX2, 128 lanes, per evaluation:
rows and sums some 40 lines from the shared cache, about 200 cycles; codes and additions 80; into the head 256
multiply-adds on one port, 300. About 600 of the node's 6,400 cycles at 0.55 evaluations a node: **about 5%**. The head
alone measured 4.9% in the first form, so 8 to 11% is expected. `research/lanes-0102/price.sh` now times lanes, rows
only, codes only and no early requests.

### Sums per ply, measured on AVX2 (2 January, 19:27 UTC)

A Haswell-family server with its worker off, one core, `bench 13`, one tree, 32 rounds in random order. The machine is
noisy: the identical copy read +1.5% [-2.7, +7.8] (paired median, 90%).

| Build | Time over the base | Ratio of lower quartiles |
|---|---|---|
| 128 lanes | +16.6% [13.5, 18.5] | +18.7% [14.7, 23.2] |
| 128 lanes, rows only | +5.8% [4.6, 11.2] | +6.6% [2.3, 13.7] |
| 64 lanes (`LANES_C=64`) | +9.5% [5.5, 13.9] | +10.1% [5.1, 14.6] |

A first run of 16 rounds was too noisy to use for more than this: without the early requests of the rows +14.3%
against +14.9% with them. Tests on this machine: 202 pass, lane tests with 128 and 64 lanes, selftest, bench 134095.
**Both widths are over 7%; the way into the head is most of it.**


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
