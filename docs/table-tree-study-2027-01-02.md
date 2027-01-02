# A hierarchy over the board: the information ceiling (from 1 January 2027)

Branch `table-tree-0101`, from `dynamic-layers-0101`. The idea: `docs/table-tree-2027-01-01.md`; its row in `plan.md`. No first screen closes it (owner).

## State

- 2 Jan, 02:45 UTC: A to C done. Trees learn blocked lines and depth is what does it; they do **not** learn the linked attacks (C). Plan for D below. Merged with `dynamic-layers-0101` at e958d21c. Nothing has trained on a server. Waiting for the review.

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

**Checks** (`cargo test tree::`, ten forms). The loss equals one worked out plainly, node by node in 64 bits, from a board of squares; slopes agree with differences through a whole batch in every table (nine in ten within 4%);
without any one level's codes the loss changes; written and read again, the same loss to the last bit; one and four threads give the same bits through whole training steps.
Loss in training = loss in validation on whole trained steps, with and without relation rows.
With the switch off, the same bytes as the trainer of `dynamic-layers-0101`, for the base and for `--dyn 2` (1 million positions).

## B. Geometries and controls

| Arm | What | Nodes | Codes a side | Numbers in the tree |
|---|---|---|---|---|
| `tiles16`, `tiles64` | 2x2, 2x4, 4x4, 4x8, board | 31 | 496, 1,984 | 50 K, 481 K |
| `lines12`, `lines48` | two trees: halves of ranks, ranks, pairs of ranks ...; the same with files | 62 | 744, 2,976 | 66 K, 506 K |
| `rand16`, `rand64` | as `tiles`, squares dealt out at random (fixed) | 31 | 496, 1,984 | as `tiles` |
| `flat32`, `flat128` | the leaves of `tiles` alone, twice as wide: a bag of codes, no merge | 16 | 512, 2,048 | 84 K, 727 K |
| `twins12` | two random trees: the control of `lines12` | 62 | 744 | 66 K |
| `lanes64`, `lanes256` | one node that sees all squares: ordinary sums and their product, no layer | 1 | 64, 256 | 98 K, 394 K |
| `tiles16l2` etc. | merges up to level 2 only | 28 | 448 | 48 K |

`flat` is larger than the tree it is measured against, the random ones are of its size. `lanes64` has more numbers in its rows but sends fewer codes into the net. `flat` has the same two steps in every leaf.

## C. Plants

- `ray`: for every bishop, rook and queen and every enemy man on one of its lines, with at least one square between them in a third tile: +1 if the line is open, -1 if exactly one man stands between, in a tile that holds neither end. The two ends say nothing about the sign.
  `file`: the same along files only, far fewer facts. Our relations already name the open lines, so these run without relations (`REL=0`).
- `open`, `signed`: the matched linked-attack plants of the dynamic layers, with the full recipe.

Measured: the share of the plant's variance that the net misses; and, of pairs of boards with the same men (for `ray` and `file`: and as many such lines a side; for the others: as many attacks, defences and attacked men), the share put in the right order (50% = knows nothing).

Share of variance missed / matched pairs in order, this Mac, one seed. 4 million positions for `file`, 12 million for the rest; rate x10 unless another is given.

| Arm | `file` | `ray` | `open`, no relations | `open`, full recipe |
|---|---|---|---|---|
| base | 76.4% / 69.9% | 65.5% / 73.8% | 79.1% / 66.3% | 54.5% / 80.0% (from the dynamic layers' runs) |
| `lanes64` | 65.1% / 76.1% | 48.9% / 80.9% | 73.2% / 69.6% | x3: 54.0% / 79.9% |
| `flat32` | 63.7% / 76.7% | 47.9% / 81.1% | 74.4% / 69.1% | x3: 54.6% / 80.0% |
| `rand16` | 68.0% / 74.5% | 54.4% / 78.4% | | |
| `tiles16` | 51.8% / 82.7% | 45.3% / 82.5% | 73.3% / 70.0% | 53.5% / 80.4% |
| `twins12` | 68.7% / 74.3% | 50.5% / 80.3% | | |
| `lines12` | **15.3% / 96.6%** | **27.2% / 90.0%** | 69.2% / 72.0% | x30: 53.2% / 80.4% |

Depth, by the last level of merges (`file`; level 0 = the leaves alone at the tree's own width):

| | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| `tiles16` | not run (`flat32`, twice as wide: 63.7%) | 65.8% | 54.1% | 52.5% | 51.8% |
| `lines12` | 47.6% | 20.6% | 17.3% | 15.9% | 15.3% |

(`ray`: `lines12` leaves alone 46.0%, whole tree 27.2%.)

Rates x1 / x3 / x10 / x30 on `file`: `tiles16` 71.1 / 63.5 / 51.8 / 47.1%; `lines12` - / 37.4 / 15.3 / 8.5%; `flat32` - / 68.6 / 63.7 / 59.7%; `lanes64` - / 72.2 / 65.1 / 64.5%; `rand16` - / 73.7 / 68.0 / 67.2%. The order of the arms is the same at every rate.
Width 64 at x10: `tiles64` 42.5%, `flat128` 59.0%.

**What this says.**

1. *Blocked lines: yes, by merging, and the geometry decides.* Same size, same training: joining ranks and files early leaves 15%, tiles 52%, random squares 68%, worse than no merging at all. Most of `lines`' lead comes from the first merge, which closes the file; the levels above add a little.
   On all lines (`ray`) tiles lead the flat bag by only 2.6 points. So the main doubt is right for 2x2 tiles: a line that crosses the middle meets too late for 16 codes. `ray` has diagonals too, which no node of `lines` holds whole.
2. *Linked attacks: no.* Beside the net with its relations no tree adds anything worth naming (53 to 55%, base 54.5%; two reads of the dynamic layers reach 41% on the same plant). Without relations the trees learn little of it too. Depth over squares does not find out who attacks whom and then whom that man defends: a code would have to carry every man's lines upwards.
   So the second condition of the brief is **not met**, and from a gain on chess one could not claim that the tree reasons over attacks.
   The mend, if wanted: give each leaf the facts of attacks that end on its squares (the net's relations, by the tile of the man attacked). Then merges join attacks instead of finding them. Price: a move changes more leaves than its own tiles. Not built.
3. These runs are short; x10 and x30 are flattered by that. One seed each: differences of two or three points are not to be trusted.

**A fault found on the way.** Without relation rows validation gave the tree an empty board, while training was right. Every plant number of a tree before commit 26aab8b1 was void and is not shown. The test now runs without relations too.

**Training cost**, this Mac, 2 threads, extra time a position over the base: `lanes64` 2 us, `tiles16` and `rand16` 20 us, `flat32` 21 us, `lines12` 30 us, `tiles64` 120 us, `flat128` 160 us (base 9 us).

## D. First screen on chess (rule written before any net)

256 columns, data `train3`, one position in three, seed 1, recipe of the finished nets. Base: the finished control (base+s3), judged again by this build. All pairs without classes gain 1.63% / 1.61% there. Results in a folder named by commit and data. Scripts: `research/table-tree/run.sh`, `arms.py`, `choose.py`, `table.py`.

1. **Short runs, 12 million:** `base`; `tiles16`, `lines12`, `flat32`, `lanes64` at x1, x3, x10: 13 nets. Each form keeps its own best rate by the mean gain on H3 and V; the lowest rate within 0.2 points of the best, since short runs flatter high rates. Random controls take their tree's rate.
2. **100 million:** the better tree, its random control, `flat32`, `lanes64`; then the other tree and its control.

Judged on H3 and V, H beside them; intervals by bootstrap over groups of 8,192 neighbouring positions, paired.

**Promising:** the better tree gains at least 1.1% over the base on H3 and on V, **and** leads `flat32`, `lanes64` and its random control on both, the 95% interval of the difference on H3 above zero for each. Anything else chooses the next step and closes nothing:

| Outcome | Next |
|---|---|
| promising | **400 million positions** of the tree and its best control beside the finished control of that length: this week a gain of 0.61% at 100 million turned into a loss at 400. If half of it lasts: second seed of the tree, `flat32` and its random control; merges up to levels 1, 2, 3; then width 64 with `flat128` on a card or the fastest server; only then discrete codes and the engine's price |
| leads the controls, gains under 1.1% | width 64; leaves that hold the attacks on their squares; into the columns only and into the head only |
| `flat32` as good, both well over the base | merging pays nothing as posed: the bag of tile codes is a cheap input of its own, compare it with the pairs and the cheap inputs; attacks in the leaves before the tree is judged again |
| `lanes64` as good | more ordinary columns are the better use; attacks in the leaves |
| the random control as good | the gain is capacity, not geometry: same as the line above |
| all gain little | the net's relations already hold what a tree finds (plant `open`): attacks in the leaves, then a tree in the place of relations instead of beside them |
| the lead grows from 12 to 100 million | length: 400 million, or a card |

**Before any closure:** rates and both ways in swept; width 64; both geometries, and one that holds diagonals; attacks in the leaves; a longer run if the lead grows with length.

**Expected** (guesses): `lines12` +0.7%, `tiles16` +0.5%, `flat32` +0.4%, `lanes64` +0.2%; 15% that one is promising by the rule. For it: blocked lines beyond the first man are in no relation of ours. Against it: the plant on linked attacks, and larger heads have not paid here.

**Hours on `madrid`** (from the base's 27 minutes for 100 million and the extra cost above, scaled by the base; the first nets will correct it, since these loops are not yet measured on AVX2):

| Nets | Minutes each | Hours |
|---|---|---|
| 13 short | 3 to 14 | 2.3 |
| better tree, random control, `flat32`, `lanes64` | 85-115, 85-115, 90, 34 | 4.9-5.9 |
| other tree and its control | 85-115 each | 2.8-3.8 |
| **In all** | | **about 11** |

The dynamic layers' reviewer dropped the short nets and trained everything at x3: that would save 2.3 hours here, but the plants want x10 or more, so I would keep the sweep.
After the first two rows (about 8 hours) the rule can be read. `tiles64` with `flat128` would take about 15 hours more on `madrid`: not asked for now.

Before the first net there: `cargo test --release -- --ignored --nocapture tree::tests::speed` (built for the machine) must show about 10 G/s or more a loop; on x86 the compiler spoilt similar loops of the dynamic layers.

**Doubts.** One seed: the intervals speak for the positions, not for the luck of a training. The codes go into the net through many numbers (U and V, 127 K and 64 K for `tiles16`), so part of a gain may be capacity; that is what the controls are for.
`lanes64` sends 64 codes, not 496; `lanes` of 496 would have 15 times the tree's numbers. An engine has to hold two trees, one for each side's view, and a king that crosses the middle mirrors a whole one.
