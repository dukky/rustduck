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

Rough, on the shared Mac (NEON, load about 5, `bench 13`, same tree of 1,039,898 nodes): **about 20 to 25% more time a
node**, far over the bar of 7%. The Mac's nodes are cheap (about 700 ns), so the share on x86 should be smaller; it has
not been measured. `research/lanes-0102/price.sh TREE` does that on an idle machine.

Where it goes, per evaluation on the Mac: the codes into the head, 128 x 16 x 2 multiply-adds, about 105 ns (250 ns
before each addition stopped waiting for the one before); the rows of both sides about 100 ns; the codes 25 ns.
Leaving out zero codes (about half are zero with trained tables) was no faster on NEON. On x86 the same idea, pairs of
codes (a quarter both zero), is built with `LANES_SPARSE=1` and not yet timed.
