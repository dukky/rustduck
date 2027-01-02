# A hierarchy over the board: the information ceiling (from 1 January 2027)

Branch `table-tree-0101`, from `dynamic-layers-0101`. The idea: `docs/table-tree-2027-01-01.md`; its row in `plan.md`. No first screen closes it (owner).

## State

- 2 Jan, 15:05 UTC: agreed: no further try of the leaves, the tree parked with the conditions in J. One test armed on `nuremberg`: K.
- 2 Jan, 15:00 UTC: H and I read (J). Plain lanes last to 512 columns (0.70 of the gain); leaves with attacks fail their rule; the tree is parked, not closed. Nothing runs.
- 2 Jan, 08:25 UTC: agreed: review of G, then H and I on `nuremberg`, after the net pairs' and the memory study's turns there. Plans and rules below, written before the nets.
- 2 Jan, 08:10 UTC: F: the tree stays by the rule, narrowly (+0.26% over `lanes128` on H3). G: attacks at both ends bring the plant to 37%, but the leaves do it alone, merging adds nothing. Nothing runs. Waiting for the second review and the word on chess nets with G.
- 2 Jan, 06:20 UTC: first screen done (E): `lines12` +0.69 / +0.73%, a tie with plain extra columns. Not promising by the rule, nothing closed. Next by the rule: attacks in the leaves, plant first. Nothing runs.
- 2 Jan, 02:45 UTC: A to C done. Trees learn blocked lines and depth is what does it; they do **not** learn the linked attacks (C). Review: the trainer is right, the plan was not; D is rewritten (`plain` in every arm, no short nets). Merged with `dynamic-layers-0101` at e958d21c. Nothing has trained on a server. The run on `nuremberg` was armed.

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

## D. First screen on chess (rule written before any net; changed after the review, 2 January)

**What the review found.** It trained nets of 12 million positions on a laptop (one seed). Gain over the base, on `val-g13` and on a held-out month (T80, March):

| | val-g13 | March |
|---|---|---|
| `lines12` x3 / x10 | +1.5 / +4.1% | +0.3 / +1.5% |
| `twins12` x3 | -0.7% | -0.9% |
| `lanes64` x3 | +7.8% | +3.3% |
| `plain`: `--fac 1 --fac-plain --fac-rate 3`, one more sum a piece with larger steps | +8.6% | +3.9% |
| over `plain`: `lines12` x3 / x10 | +0.1 / +0.4% | +0.2 / +0.2% |
| over `plain`: `lanes64` x3 | +1.2% | +0.5% |

So most of what a tree gains in a short run looks like faster learning of plain piece facts, a head start of the kind that turned into a loss at 400 million. My first plan would have taken it for a gain. Therefore **every arm and the base now have `plain`** (default of `arms.py` on chess; the finished control no longer serves), and there are no short nets.
Rounding: codes in steps of 1/127 cost 0.1% of loss; in steps of 1/7, four bits, 31% in a net not trained for it. At x10 about half the gates of the upper levels are shut or saturated.

256 columns, data `train3`, one position in three, seed 1, recipe of the finished nets, 100 million positions. In this order: `base`, `lines12x10`, `lanes64x3`, `twins12x10`, `flat32x10`. `tiles16x10` only if `lines12` leads (its own control `rand16x10` then by hand). Judged on H3 and V, H beside them; intervals by bootstrap over groups of 8,192 neighbouring positions, paired (`table.py`).

**Promising:** `lines12` gains at least 1.0% over the base on H3 and on V, **and** leads `twins12`, `lanes64` and `flat32` on both, the 95% interval of each difference on H3 above zero. Anything else chooses the next step and closes nothing:

| Outcome | Next |
|---|---|
| promising | 400 million of `base`, `lines12` and its best control; if at least half of the lead lasts, a second seed, then levels 1, 2, 3, then discrete codes trained as such, then the engine's price |
| leads the controls, gains under 1.0% | does not count before the same three nets at 400 million; `tiles16`, `rand16`; width 64 on a card |
| `lanes64` as good or better (the review's short nets point there) | the codes of squares pay no more than ordinary columns: attacks in the leaves, before the tree is judged again |
| `twins12` as good | capacity, not geometry: as the line above |
| `flat32` as good, both over `lanes64` | merging pays nothing as posed: the bag as a cheap input of its own, at 400 million first; attacks in the leaves |
| all near the base | the net's relations already hold what a tree finds (plant `open`): attacks in the leaves, then a tree in the place of relations |

*Attacks in the leaves*, what would be built next in the cases above: every leaf's first sum also gets a row for each relation of the net (attack or defence, kinds and squares) that ends on one of its squares. Controls: the same rows summed over the whole board (`lanes`), the same leaves without merges, relations dealt to random leaves. Plant first: `open` must fall clearly below the net's 54.5% and near the dynamic layers' 41%, before any chess net.

**Before any closure:** rates and both ways in swept on chess; width 64; both geometries, and one that holds diagonals; attacks in the leaves; 400 million if the lead grows with length.

**Expected** (guesses, after the review): over the base with `plain`, `lines12` +0.3%, `lanes64` +0.4%, `twins12` 0, `flat32` +0.2%; 5% that `lines12` is promising.

**Where:** `nuremberg`, 8 threads, after the dynamic layers' nets there; `run.sh` waits for them. `tiles16x10` follows by itself if `lines12` leads the base and all controls on both sets (`leads.py`).

**Hours on `madrid`** for comparison (27 minutes for the finished base, extra cost scaled from this Mac; `plain` not included, AVX2 not measured): `base` 0.5, `lines12` 1.9, `lanes64` 0.6, `twins12` 1.9, `flat32` 1.5: **about 6.5**; `tiles16` and `rand16` 2.8 more.
Before the first net: `cargo test --release -- --ignored --nocapture tree::tests::speed`, built for the machine, should show about 10 G/s or more a loop; on x86 the compiler spoilt similar loops of the dynamic layers.

**Doubts.** One seed: the intervals speak for the positions, not for the luck of a training. Only `lines12` was tried at x10 on chess; `flat32`, `twins12` and `lanes64` get one rate each, and a close result asks for another rate of the control first.
The controls are not equal in every respect: `lanes64` sends 64 codes against 744 of `lines12`, `flat32` 512 with more numbers of its own; `twins12` is the equal one. An engine has to hold the trees for each side's view, and a king that crosses the middle mirrors a whole view.

## E. First screen: result (2 January, 06:17 UTC; `nuremberg`, trainer 4e448288, 100 million, seed 1)

Gain over the base, which has `plain` too; 95% intervals for the positions only.

| Arm | H3 | V | H | `lines12` over it, H3 | V | Training |
|---|---|---|---|---|---|---|
| `lanes64` x3 | +0.74 [0.59, 0.89] | +0.79 [0.41, 1.17] | +0.73 | -0.05 [-0.21, +0.10] | -0.06 [-0.52, +0.38] | 9 min |
| `lines12` x10 | +0.69 [0.53, 0.85] | +0.73 [0.32, 1.10] | +0.69 | | | 20 min |
| `flat32` x10 | +0.30 [0.14, 0.45] | +0.37 [0.00, 0.76] | +0.29 | +0.40 [+0.25, +0.54] | +0.36 [0.00, +0.72] | 17 min |
| `twins12` x10 | +0.12 [-0.03, +0.28] | +0.24 [-0.13, +0.60] | +0.12 | +0.58 [+0.41, +0.74] | +0.50 [+0.18, +0.83] | 22 min |

`tiles16` was not trained: `lines12` does not lead every control.

**Reading, by the table in D:** the row "`lanes64` as good or better". The tree does not pay more than a few ordinary columns with a product of their own, which are far cheaper. But geometry is real on chess too: the same tree over random squares gains nothing certain, and the tree of ranks and files leads it and the bag of tiles on H3 with room.
The net uses the upper levels little: what a level sends into the columns falls from 0.154 (leaves) over 0.055, 0.032 and 0.015 to 0.009 (the board). All gains are under 1%, so none counts before 400 million.

**Not settled:** one seed; one rate each (`lanes64` only at x3, the others only at x10); whether the gains of `lines12` and `lanes64` add up, which would mean that the tree sees something that columns do not.

**Next** (agreed 2 January): F and G below, together.

## F. Do the gains of tree and columns add up? (rule written before the nets)

`nuremberg`, 100 million, `plain`, seed 1, as in E: `lines12x10+lanes64x3`, both parts in one net, each with the start it has alone; and `lanes128x3`, so that a gain of the pair cannot be just more columns. Base, `lanes64` and `lines12` are those of E (the trainer gives the same bytes for them).

**The tree stays only if the pair beats both `lanes64` and `lanes128`, the 95% interval of each difference on H3 above zero.** Otherwise it goes, in this form; attacks in the leaves (G) are judged by themselves. If it stays, its gain is still under the eye of 400 million positions before it counts.
Expected (guesses): pair +1.05%, `lanes128` +0.95%; 30% that the tree stays.

**Result** (2 January, 07:04 UTC, trainer 4b6607da). Gain over the base [95%]:

| Arm | H3 | V | H | Pair over it, H3 | V | Training |
|---|---|---|---|---|---|---|
| `lines12` and `lanes64` together | **+1.27 [1.10, 1.45]** | +1.48 [1.08, 1.86] | +1.27 | | | 23 min |
| `lanes128` | +1.01 [0.83, 1.18] | +1.32 [0.87, 1.77] | +1.01 | **+0.26 [0.11, 0.43]** | +0.17 [-0.23, +0.52] | 10 min |
| `lanes64` | +0.74 [0.59, 0.89] | +0.79 | +0.73 | **+0.53 [0.37, 0.70]** | +0.70 [0.30, 1.09] | 9 min |
| `lines12` | +0.69 [0.53, 0.85] | +0.73 | +0.69 | +0.58 [0.42, 0.73] | +0.75 [0.36, 1.12] | 20 min |

The tree stays by the rule: both intervals on H3 are above zero. The gains nearly add up (0.69 + 0.74 = 1.43, together 1.27). But 0.26% over twice the columns is small, V does not confirm it by itself, and it is one seed.
`lanes128` shows something of its own: 64 more columns with a product are worth another 0.27%.

## G. Attacks in the leaves (written before the runs)

`--tree-attacks end`: a leaf's first sum also gets a row of 2C numbers for every relation of the net (who attacks or defends whom, kinds and squares) that **ends** on one of its squares; 75,040 rows a tree, zero at the start.
`both`: and another row for every relation that **starts** there. For the linked plant that matters: a man that is attacked and defends another has both facts in its own leaf only with `both`; with `end` a merge has to find out that they belong to the same man.
The price for an engine: a move changes every leaf where a relation begins or ends, not two to four tiles.

Plant `open`, full recipe without `plain` (as the dynamic layers' runs), 12 million, on the Mac. **No chess net unless a form misses less than 48%** (base 54.5%, two reads of the dynamic layers 41%), and a second independent review before that.
Controls: `lanes24` with the same rows summed over the whole board (as many numbers as `lines12` has with `end`), the leaves alone without merges, random squares.

**Result** (2 January, 08:10 UTC, trainer 998e4e53). Share missed / matched pairs in order; base 54.5% / 80.0%, `d2` of the dynamic layers 41.0% / 87.4% (at x3).

| Arm | Attacks | x3 | x10 |
|---|---|---|---|
| `lines12` | both ends | 41.8% / 86.9% | **37.1% / 89.7%** |
| `tiles16` | both ends | 41.8% / 87.3% | 37.5% / 89.6% |
| `tiles16`, leaves alone, no merges | both ends | 42.3% / 86.6% | 37.6% / 89.5% |
| `rand16` | both ends | 44.1% / 86.2% | 38.3% / 89.1% |
| `lanes24`, one sum over the board | both ends | 48.2% / 83.9% | 51.2% / 83.0% |
| `lanes24` | end only | 48.6% / 83.2% | |
| `tiles16` | end only | 49.2% / 82.9% | |
| `lines12` | end only | 50.4% / 82.2% | |

**Reading.**

1. The bar of 48% is passed by every form with small leaves and both ends, and by none with the end only. So the fact needed is the one foreseen: that the attack *on* a man and the attack *by* the same man meet in one small place.
2. **Merging is not what does it.** The leaves alone are as good as the whole tree at both rates, and random groups of four squares are nearly as good. Here the hierarchy is not needed; the useful thing is *many small sums, each with a product of its own*. This is no evidence for depth.
   Added 2 January, 09:00 UTC: the reviewer's control `tiles16l0x3a`, the same leaves with the two attacks of a man kept apart: 50.31% / 82.33%, against 42.3% / 86.6% with both in one leaf.
3. `lanes24` has as many numbers as `lines12` with the end only, but 24 codes against 256 of the leaves. So part of its distance may be the number of codes, not the small place. A wider one was not run.
4. Dynamic layers were not run at x10 at this length, so 37% against 41% is no fair race.

**For chess, proposed, after the second review:** the leaves alone with both ends (`tiles16l0`, x3 and x10), not the whole tree. Controls: the same rows summed over the board (`lanes24` with both ends, which shows how much is only faster learning of the relations), `tiles16` with merges, and the base, all with `plain`. An engine would hold 16 sums a side and work out a leaf again when a relation begins or ends there.

## H. Why do plain lanes gain? (written before the nets)

`lanes128` at x3 gained 1.01 / 1.32%, while a net simply 32 columns wider gained nothing (+0.01 / +0.05%, `w288` in `docs/factored-pairs-2027-01-01.md`). Both are sums over the men. What differs:

1. **Rate.** Lanes learn at x3, `w288` at x1. Larger steps for the piece rows alone gave +0.61% at 100 million and **-0.33% at 400 million**. The base has `plain` at x3, but only on 64 of a side's 128 free columns; the lanes reach all of them.
2. **No king buckets.** One row a man instead of eight, so each learns from all positions. (The net's shared rows do that too, at x1.)
3. **The way in.** An ordinary column meets one partner and the head. A lane is multiplied with a partner of its own, and the product then goes into every free column *before* their product (products of products) as well as into the head.
4. **Number.** 256 more sums a side against 32.

| Arm (256 columns unless said) | Tells |
|---|---|
| `lanes128` at x1 | the rate |
| `lanes128x3c`, into the columns only; `lanes128x3h`, into the head only | the way in. The head alone is nearly what ordinary columns do |
| `basew`: the base, `plain` on all 128 free columns | how much is the same plain learning on the columns that the base's `plain` leaves out. Added by me |
| `base+h512`, `lanes128x3+h512` | what is left at twice the width; rows, pairs, `plain` and the lanes' columns grow in proportion, the lanes stay 128 |

**Reading, on H3 and V, one seed:** *head start* if `basew` or the change from x1 to x3 makes up more than half of the lanes' 1.01% on H3; then nothing counts before 400 million, and lanes are parked if that shows a loss. *The way in*: the form that keeps at least 80% of the gain on H3 goes on alone.
*Width*: r = gain at 512 over gain at 256 (means of H3 and V); above 0.6, as the dynamic layers, 400 million at 512; below 0.3 parked.
Expected (guesses): x1 +0.5%, `c` +0.8%, `h` +0.5%, `basew` +0.3%, at 512 +0.5%.

**Price on paper**, full net (1,024 columns a side), AVX2, percent of a node's time; scale as in the dynamic layers' notes (about 4,700 cycles a node, 0.56 evaluations a node). Each line may be off by half.

| `lanes128` | Into the head | Into the columns |
|---|---|---|
| 256 more sums a side, no king bucket: 2 to 4 rows a move and side | 1 to 2 | 1 to 2 |
| 128 products a side | 0.5 | 0.5 |
| 128 codes x 16 head sums, two sides | 1.5 to 2 | |
| 128 codes x 512 free columns, two sides: 131,000 multiplications an evaluation, 8,000 vector ones | | 50 or more |
| **In all** | **3 to 5** | **out of reach as it is** |

So only the head's way is cheap, and there a lane is little else than an ordinary pair of columns. If the gain sits in the columns' way, it needs a thin form (each code into a few columns) before it is worth anything.

## I. Screen of the leaves with attacks at both ends (written before the nets)

100 million, `plain`, seed 1, base of E. Trains only after the second independent review (the script waits for a file `REVIEWED`).

`tiles16l0` with both ends at x3 and x10, **leaves alone**; `tiles16` with both ends at x3, with merges; `lanes24` with both ends at x3, the same relation rows in one sum: how much is only faster learning of relations; and `tiles16l0x3hb`, into the head only, the cheap form.

**Added after the reviewer's first reading, before any net:** `lanes24` differs from the leaves in two ways, one place against sixteen and 24 codes against 256. The sharper control is `tiles16l0x3a`: the same leaves, rows, codes and rate, but the row of a relation's start goes to another leaf, five further on. So what attacks a man and what he attacks never meet. It takes the place that `lanes24` had in the rule; `lanes24` stays beside it.

**Promising:** the better leaves gain at least 1.0% over the base on H3 and V **and** the leaves at x3 lead `tiles16l0x3a` on both, the 95% interval on H3 above zero. If the gain is there without that lead, it is many small sums over relations that pay, not linked attacks. If `tiles16` with merges leads the leaves with its interval above zero, merging stays in; otherwise it is dropped for this form.
If x10 is the better rate, `tiles16l0x10a` is needed too before that is said.
*After the review (2 January, 0cd97fba approved):* in nets of 6 million positions the reviewer saw over the base, val-g13 / March: leaves +3.2 / +1.0%, kept apart +2.5 / +0.8%, `lanes24` +1.7 / +0.5%. So about three quarters of the early gain is rows and products, not the link. Order: leaves x3, apart x3, head only, `lanes24`, leaves x10; `tiles16` with merges only if the leaves pass.
Then, in this order: beside the dynamic layers' `q2` at 400 million and at 512 columns; no engine work before that. If not promising: one try with more, smaller groups (one a square, its man and its relations), since the plant says that many small products matter; then parked.
Expected (guesses): leaves +1.1%, `lanes24` +0.5%, `tiles16` +1.1%, head only +0.7%; 35% promising.

**The same idea as the dynamic layers' two reads?** Largely. There a relation's row is a 16 x 16 matrix; the sum of all rows, applied twice, multiplies what one relation says with what another says, and the 16 lanes keep apart *whom* they are about: a learned address, as one matrix's column must meet the other's row. Here the address is given: the leaf where a relation begins or ends. Both are products of two relation sums, kept apart by place, so that only facts about the same man meet.
What differs: the reads have a learned address, and can pass a question from the men through both links. The leaves have 16 fixed places, no matrix and no question, and 64 numbers a relation and side instead of 272 (`q2`) or 512 (`d2`). On the plant they are equal or better (37.6% at x10 against 41.0%, which was at x3).
So they are rivals: **the cheaper in the engine wins**, if its gain at 400 million and 512 columns is not clearly smaller.

**Price of the leaves on paper**, same basis (18.6 changed rows an update, both sides together; the relations' rows now have 512 bytes):

| Percent of a node's time, AVX2 | Leaves, both ways in | Leaves, into the head only | `q2`, own table (its notes) | Shared sums (its notes) |
|---|---|---|---|---|
| Rows: 2 x 32 bytes behind each relation row, 12% more | 2 to 3 | 2 to 3 | | |
| 16 x 32 sums a side kept and carried along | 1 to 3 | 1 to 3 | | |
| A changed leaf again (about 14 of 32): product, 16 x 32 matrix, product | 3 to 4 | 3 to 4 | | |
| Its 16 codes into 16 head sums; if the output bucket changes, all leaves | 1 to 2 | 1 to 2 | | |
| Its 16 codes into the free columns (512 at full width) | 25 or more | | | |
| **In all** | **over 30** | **7 to 12** | **about 12** | **about 1.5** |
| Table | 4.8 MB | 4.8 MB | 20.4 MB | none |

The leaves are cheaper than `q2` only without the way into the columns, and never as cheap as the shared sums. If those keep the gain, they win. The leaf's own matrix could become a small table or go; untested.

## J. Results of H and I (`nuremberg`, 11:18 to 14:56 UTC, trainer 0cd97fba, 100 million, seed 1)

Gain over its own base [95%, positions only]:

| Arm | H3 | V |
|---|---|---|
| `lanes128` x3, both ways in (F) | +1.01 [0.83, 1.18] | +1.32 [0.87, 1.77] |
| x1 | +0.51 [0.34, 0.66] | +0.59 [0.24, 0.94] |
| x3, columns only | +0.95 [0.76, 1.11] | +0.90 [0.48, 1.35] |
| x3, head only | +0.79 [0.60, 0.96] | +1.05 [0.65, 1.46] |
| `basew`, `plain` on all free columns | -0.03 [-0.19, +0.11] | -0.33 [-0.69, +0.06] |
| **512 columns**, x3, both ways | **+0.83 [0.69, 0.98]** | **+0.80 [0.44, 1.14]** |
| `tiles16l0` x3, attacks at both ends | +0.88 [0.71, 1.05] | +1.07 [0.67, 1.43] |
| the same, kept apart (`a`) | +0.90 [0.73, 1.05] | +0.90 [0.55, 1.26] |
| the same, head only | +0.93 [0.75, 1.08] | +0.70 [0.34, 1.07] |
| the same, x10 | +0.89 [0.72, 1.06] | +1.06 [0.68, 1.45] |
| `lanes24` x3, same relation rows in one sum | -0.03 [-0.20, +0.11] | +0.03 [-0.32, +0.40] |

**Lanes, by the rule of H.**

- *Rate:* x3 over x1 is +0.50 of the 1.01 points on H3, 0.73 of 1.32 on V: about half. On H3 just under my line of "more than half", on V over it. So a head start is not excluded.
- *Not the plain learning that the base lacks:* `basew` gains nothing. The other half must come from the products or from rows without king buckets; these two were not separated.
- *Way in:* each way alone keeps most of it. On H3 the columns keep 94%, the head 78%, just under my line of 80%; on V it is the other way round, 68 and 79%. The rule names the columns, but that form is far too dear. I would go on with the head.
- *Width:* mean gain 1.16% at 256, 0.81% at 512: r = 0.70 (H3 alone 0.82, V alone 0.61), over the line of 0.6. Drawn out once more, about 0.55% at 1,024. At 512 only the form with both ways was trained.

**Price of the head's way on paper**, full net. Each lane is the product of two sums, so it is 256 more sums a side, not 128, 2 to 4 rows a move and side. Percent of a node's time: AVX2 3 to 5, AVX-512 perhaps 2 to 3. The columns' way as trained: 50 or more.
At the rough scale of the dynamic layers' notes (25 Elo for 1% of loss, 1.1 Elo for 1% of time) the head's way breaks even near 0.2% of loss.

**Against it:** one seed; 100 million; half of the gain hangs on the rate, and larger steps for piece rows turned from +0.61% into -0.33% at 400 million; the head's way at 512 is untested; 1,024 is drawn out from two points.

**Next test, proposed:** 400 million at 512 columns, seed 1, on `train8`: `base+h512` and `lanes128x3h+h512`, about 2.5 hours of `nuremberg`; with the form of both ways 1.5 hours more. Goes on if at least +0.4% is left on H8 and V.

**Leaves, by the rule of I: not promising.** They miss 1.0% on H3, and they do not lead the same leaves with the two attacks kept apart (-0.02 [-0.14, +0.11] on H3, +0.16 [-0.11, +0.43] on V). They lead `lanes24` by 0.91 / 1.03 points, but that only shows that many small products beat one.
The link that solves the plant is worth nothing measurable on chess at this length. `lanes128` gains as much without any relation row. The rule leaves one try, one group a square; after the tie with `a` I would not spend it, which is a departure from the rule and not mine to decide.

**The tree: parked, not closed.** What speaks for it is the pair's +0.26 [0.11, 0.43] over `lanes128` on H3, not confirmed on V, at a far higher price. Not done of the list "before any closure": width 64, a geometry with diagonals, both ways in on chess, length.
It reopens if the lanes last to 400 million and the pair then leads them on both sets with intervals above zero, or if a cheap form for its leaves and first merge turns up.

## K. Do the plain lanes last? (written on 2 January, before the nets)

400 million positions of `train8` (one in eight), 512 columns, `plain`, seed 1: `base+h512+s8` and `lanes128x3h+h512+s8`, the lanes into the head only, the one form an engine could afford. Judged on H8 (H without the positions in `train8`) and V, H beside them. Script `next400.sh`: waits for the memory study's timing, writes `verdict400.txt`.

**Bar: at least +0.4% on H8 and on V, both 95% intervals above zero.** Then the price is measured in the engine before anything else. Below it the lanes stop here: what they gained at 100 million was mostly a head start, or sat in the columns' way.
No 100 million net of this form at 512 exists (both ways in gave +0.83 / +0.80% there, other data), so a smaller gain mixes length, way in and data.
Expected (guesses): +0.5% on H8, +0.6% on V; 50% that it goes on.
