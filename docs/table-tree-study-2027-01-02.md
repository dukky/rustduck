# A hierarchy over the board: the information ceiling (from 1 January 2027)

Branch `table-tree-0101`, from `dynamic-layers-0101`. The idea: `docs/table-tree-2027-01-01.md`; its row in `plan.md`. No first screen closes it (owner).

## State

STATE

## A. The part (`tools/nnue-trainer/src/tree.rs`, switch `--tree GEOMETRY`)

**Form.** Each side sees the board as the net does (own men first, its king on files a-d). The 64 squares are cut into 16 leaves of four. Every node has a code of C real numbers in [-1, 1].
glu(u) = clip(first half of u) x clip between 0 and 1 (1/2 + second half): a learned product of two sums, so one node can say "this and that".

- leaf: e = glu(constant + a row of 2C numbers for every man on it), code = glu(constant + L e);
- merge: code = glu(constant + A (left code) + B (right code)).

Every place has its own numbers; both sides use the same ones. C = 16 or 64. Nothing is rounded, not even in the file.

**Where the codes enter.** Those of all 31 nodes, by two ways at once (`--tree-into both|head|cols`):

- *columns*: times one matrix, added to the side's own 128 free columns (64 of each half, those that no relation feeds) **before** they are clipped and multiplied in pairs. So a code can be multiplied with the ordinary sums of the net, and no bucket is needed;
- *head*: times a matrix of the output bucket and side, added to the 16 sums of the head's first layer, as in the dynamic layers.

Both are plain sums over nodes. An engine would carry them along like the accumulators: a node whose code changed replaces its share, and nothing is worked out again for the others.

**Start and rate.** All random, drawn from the run's `--seed`: codes near 0.25-0.3 at every level, what goes into the net small. Every node has a slope from the first batch. `--tree-rate`: step of everything inside the tree over the net's; the two matrices into the net learn at the net's rate.
Each log gives for every level the size of its codes, the share past the clip, the share of gates at an end, and how much it sends into the head and the columns.

**Checks** (`cargo test tree::`, nine forms). The loss equals one worked out plainly, node by node in 64 bits, from a board of squares; slopes agree with differences through a whole batch in every table (nine in ten within 4%);
without any one level's codes the loss changes; written and read again, the same loss to the last bit; one and four threads give the same bits through whole training steps.
With the switch off, the same bytes as the trainer of `dynamic-layers-0101`, for the base and for `--dyn 2` (1 million positions).

## B. Geometries and controls

| Arm | What | Nodes | Codes a side | Numbers in the tree |
|---|---|---|---|---|
| `tiles16`, `tiles64` | 2x2, 2x4, 4x4, 4x8, board | 31 | 496, 1,984 | 50 K, 481 K |
| `lines12`, `lines48` | two trees: halves of ranks, ranks, pairs of ranks ...; the same with files | 62 | 744, 2,976 | 66 K, 506 K |
| `rand16`, `rand64` | as `tiles`, squares dealt out at random (fixed) | 31 | 496, 1,984 | as `tiles` |
| `flat32`, `flat128` | the leaves of `tiles` alone, twice as wide: a bag of codes, no merge | 16 | 512, 2,048 | 84 K, 727 K |
| `lanes64`, `lanes256` | one node that sees all squares: ordinary sums and their product, no layer | 1 | 64, 256 | 98 K, 394 K |
| `tiles16l2` etc. | merges up to level 2 only | 28 | 448 | 48 K |

The controls are somewhat larger than the tree, never smaller. `flat` has the same two steps in every leaf.

## C. Plants

- `ray`: for every bishop, rook and queen and every enemy man on one of its lines, with at least one square between them in a third tile: +1 if the line is open, -1 if exactly one man stands between, in a tile that holds neither end. The two ends say nothing about the sign.
  `file`: the same along files only, far fewer facts. Our relations already name the open lines, so these run without relations (`REL=0`).
- `open`, `signed`: the matched linked-attack plants of the dynamic layers, with the full recipe.

Measured: the share of the plant's variance that the net misses; and, of pairs of boards with the same men (for `ray` and `file`: and as many such lines a side; for the others: as many attacks, defences and attacked men), the share put in the right order (50% = knows nothing).

RESULTS
