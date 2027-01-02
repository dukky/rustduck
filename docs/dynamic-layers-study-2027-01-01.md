# Position-dependent layers: the study (from 1 January 2027)

Branch `dynamic-layers-0101`, from `factored-pairs-0101`. The idea: `docs/dynamic-layers-2027-01-01.md`; the programme: its row in `plan.md`. No first screen closes it (owner).

## State

- **2 Jan, 13:00 UTC: parked, not closed.** No variant goes to the card. Results, decision and what reopens it: section H. Nothing of ours runs.
- 2 Jan, 10:50 UTC: **`d2` at x1, 400 million: +1.40 [+1.20, +1.60] / +1.88% [+1.35, +2.42]** (H8 / V), more than at 100 million. Over `q2` x3: 0.39 [+0.23, +0.55] and 0.30 [-0.12, +0.75]; over `d2` x3: 0.26 [+0.14, +0.40] and 0.44 [+0.11, +0.81]. At its better rate the question from the men pays at length on H8, and is ahead on V without certainty (`q2` at x1 was worse at 100 million and is not known at 400). Corrects section F.
- 2 Jan, 10:20 UTC: **sharing costs nothing in quality:** at 512 columns, 100 million, `s2` +0.58 [+0.44, +0.70] / +0.76% [+0.47, +1.08] (H3 / V), `q2` with its own table +0.52 / +0.68%. `p2` +0.35 / +0.35%; `s2` ahead by 0.22 [+0.09, +0.36] and 0.41 [+0.07, +0.74]. `f1`, `f2`, then `l2` run on `madrid`; the price by parts on `canada` after its net (about 11:30).
- 2 Jan, 08:45 UTC: shared form built, reviewed (f2b016e3) and training on `madrid` at 512 columns (`go.sh`; more lists can be put into its file `next`); `d2` x1 at 400 million on `canada` until about 10:40. First price measured: section G.
- 2 Jan, 07:40 UTC: all nets of the night in, both servers handed back. Results and proposal in section F. Next, if approved: shared sums.
- 1 Jan, 22:50 UTC: trainer done and tested (A), plan for B and C below, first plants run. Nothing has trained on a server.
- 2 Jan, 05:00 UTC: `n2` at 400 million in (+0.78 / +1.22%, `q2` ahead by 0.23 [+0.09, +0.39] and 0.36 [+0.02, +0.69]); `nuremberg` handed on. `d2+plain` over base+plain +1.14 / +1.19%, as without it: not faster plain learning. `madrid`: `q2`, `n2` at x1, then 512 columns (`run4.sh`).
- 2 Jan, 03:50 UTC: seven nets at 100 million in, and `d2` at 400 million: its gain lasts there (+1.14% H8, +1.45% V). `q2` at 400 million trains on `nuremberg` (then `n2`); `madrid` trains `d2+plain`, then `q2` and `n2` at x1 (`run2.sh`, `run3.sh`).
- 2 Jan: review done, trainer 4bdbfebf approved; the server run starts.
- 1 Jan, 23:40 UTC: plants at 12 million in. The review's first point (rounding of q0) mended; its full report awaited, then `madrid`.
  To start there: put `tools/nnue-trainer` of the approved commit into `~/dynlayers/src`, build it with `RUSTFLAGS="-C target-cpu=native"`, copy the binary to `~/dynlayers/nnue-trainer`, copy `research/dynamic-layers/{arms,choose,table}.py` and `run.sh` beside it,
  write the short commit into `REV`, then `nohup setsid ./run.sh`. Data and the finished control are linked there already. It stops and restarts the OpenBench worker itself. Results: `runs/REV-train3/results.tsv`; `table.py` gives gains with intervals. Look at the rounding line in the first net's log before trusting any loss.

## A. The part (`tools/nnue-trainer/src/dynamic.rs`, switch `--dyn R`)

**Form.** Every relation has a row of 2 x 16 x 16 numbers in a table of its own (75,040 rows). For each side W1, W2 = a constant matrix + the sum of its relations' rows.
q0 = clip(constant + a row of 16 numbers for every man): 16 extra lanes of the piece sums that nothing else uses. They have no king buckets, and the king's own row is among them.
q1 = clip(q0 + W1 q0), q2 = clip(q1 + W2 q1), clip to +-1. R = 1, 2, 4 reads; four use W1, W2, W1, W2. Width 16 or 32.
The factors s1, s2 of the proposal are not separate: a factor and the step size of the rows do the same thing, so it is the rate that is swept.

**Into the head.** The head's first layer has 16 sums for each output bucket (fifteen go on through the activation, one straight to the output). The 32 numbers of q2 (both sides) times a learned 32 x 16 matrix of that bucket are added to these sums.
So every neuron of the head can use them beside the 256 ordinary products.

**Start.** All rows and constant matrices zero; q0's rows random (q0 near 0.3) and the matrix into the head random (+-0.06). The net then starts as one with 16 more plain lanes a side, and every part has a slope from the first batch:
the rows' slope is (slope at the head) x q, and neither is zero. The tests print and check it. Each `--seed` has its own start, the same in all arms of that seed.

**Two knobs.** `--dyn-rate`: step size of the matrices over the net's. `--dyn-range Z`: the clip Z times as far away. At Z = 1 half of q2 stood at the clip in the first plants; at Z = 4 none, and it learned a little better.

**In whole numbers, as an engine would hold it:** rows one signed byte a number (1/256), their sums 16 bits; q0's rows and sums 16 bits (1/8128), q 16 bits (1/2032); products in 32 bits. (q0's rows were first kept in 1/508; the reviewer found that this is far too coarse for a net trained on chess at Z = 4: an error of 12% in what goes into the head. The plants' numbers below are from before that change.) Every loss reported is that of this rounded form. Each log gives the size of the rounding error beside the signal
(about 3% of it, root mean square, in the first plants), the share at the clip, by how much each read changes q, and the slopes of every part and read.

**Controls**, all with the same 16 lanes q0 and the same way into the head:

| Arm | What | Numbers of its own |
|---|---|---|
| `d2` | two reads, the idea | 38.4 M |
| `d1` | one read | 19.2 M |
| `q2` | two reads from a learned constant instead of q0; q0 is added after them | 38.4 M |
| `n2` | fixed network on the same 512 sums: y_i = sum over j of A_ij clip(W1_ij) clip(W2_ij), added to q0. 512 multiplications a side like `d2` | 38.4 M |
| `d0` | the 16 lanes alone: what they gain by themselves | 12 K |
| `d4`, `w2` | four reads; two reads of width 32 | 38.4 M; 153.7 M |

`q2` is a strong control: two reads from a constant still join two relations; only the men's part in the question is missing. If it ties with `d2`, reads work but need no question, which is cheaper, and that is no failure of the idea.
`n2` multiplies matching entries only; a control that learns to mix the same numbers comes later (below).

**Checks.** The loss equals one worked out by plain matrix sums; slopes agree with differences through a whole batch in every table (nine in ten within 5%; the rest cross a clip); written and read again, the same numbers;
with the switch off, the same bytes as the trainer of `factored-pairs-0101` (1 million positions); one and four threads give the same bits through whole training steps, moments included.
After an audit by Codex: workers no longer take a second exclusive reference to the shared state, here and in `factored.rs` and `allpairs.rs`. The files before and after that change are the same for the base, `d2`, `q2`, `n2`, `--fac` and `--ap` (`research/dynamic-layers/same.sh`).
`factored.rs` still starts every seed alike; left so because its nets are finished.

**Training cost** (before 2 January, 02:30 UTC; since then two products are spelt out for x86, because the compiler had turned them into gathers of single numbers: 125,000 positions a second instead of 72,000 on `nuremberg`, the same bytes). The reads are worked out relation by relation: a row stays in the nearest cache and meets all its positions. A two-read net takes about 1.85 times as long as the control, one read 1.6 times, not the four times that its table suggests.

## B. Plants: does two-step learning work at all? (`--plant`, on this Mac)

The target is the plant alone. Measures on the validation set V: the share of the plant's variance that the net misses, and, of pairs of boards with the same men, as many attacks, defences and attacked men on each side but different plants,
the share that the net puts in the right order (50% = knows nothing).

- `chain`, `kchain`: men that are attacked and defend others; only others near the king. Counting goes a long way here: after 12 million positions the ordinary net orders 89% of the matched pairs. Too easy.
- `signed`: each attacked man counts (light attackers less heavy ones) x (defended men on the king's side less others). Two relations.
- `open`: the same, the second sign for whether another own pawn stands on the defended man's file. A third fact that neither relation holds: here the question q0 should matter.

**To show:** `d2` clearly ahead of `base`, `d1` and `n2` on `signed` and `open`, and ahead of `q2` on `open`. If not, mend the training first.

First numbers, 4 million positions, rate x3 (missed share / matched pairs in order):

| Plant | base | `d1` | `d2` | `q2` | `n2` |
|---|---|---|---|---|---|
| `kchain` | 51.5% | 43.6% | 38.8% | 42.3% | 46.5% |
| `signed` | 65.2% / 72.0% | 56.7% / 77.1% | 48.0% / 80.2% | 47.7% / 80.0% | 57.4% / 76.3% |
| `kchain`, 12 million | 30.3% / 89.3% | | 20.9% / 94.1% | | |
| `signed`, 12 million | 42.1% / 82.7% | 37.6% / 85.7% | **26.4% / 90.9%** | 29.7% / 89.3% | 30.5% / 88.4% |
| `open`, 12 million | 54.5% / 80.0% | 48.7% / 83.7% | **41.0% / 87.4%** | 42.4% / 87.2% | 43.2% / 86.2% |

**Reading (12 million, one seed):** two reads learn linked facts that the ordinary net learns badly, and clearly better than one read: the training works. They lead the fixed network and the fixed question by 1 to 4 points only,
and on `open`, where the question should matter most, by 1.4 points. So the plants do not yet show that a question from the men is worth much; all nets were still learning at this length.

(`kchain` at 4 million: `d1`, `q2`, `n2` with Z = 1; an earlier build with another start.) Rates for `d2` on `kchain`, 4 million: x1 41.9%, x3 38.8%, x10 45.6% at Z = 4; x1 41.6%, x3 40.0%, x10 46.9% at Z = 1. On `signed`: x3 48.0%, x1 52.3% at Z = 4; x3 52.8% at Z = 1. Width 32 is no better so far (39.3%): at this length it is learning time that lacks, not room.

## C. First screen on chess (rule written before any net)

Server `madrid`, 4 threads, 256 columns, data `train3`, one position in three, seed 1, recipe of the finished nets. Base: the finished control, judged again by this build. Results in a folder named by commit and data.

1. **Short runs, 12 million positions:** `base`; `d2`, `q2`, `n2` each at x1, x3, x10 (`d2`, `q2` with Z = 4); `d2` at x3 with Z = 1. Eleven nets, those at x3 first. Each form keeps its own best rate by the mean gain on H3 and V. If x3 and x10 are within 0.3 points, x3: short runs flatter high rates.
2. **100 million positions:** `d2`, `q2`, `n2`, `d1` (at the rate of `d2`), `d0`, in this order. `choose.py` picks the rates by this rule, so that the server goes on by itself (`run.sh`).

Judged on H3 (H without the positions that are in the training data) and V; H beside them.

**Changed after the review, before any net on the server (this replaces steps 1 and 2).** The reviewer trained nets of 12 million positions on a laptop (one seed, x3, Z = 4; gain on V / a held-out month): `d2` +3.7 / +1.4%, `q2` +2.0 / +0.9%, `n2` +1.0 / +0.7%,
and `q1`, one read from a fixed question, +0.9 / +0.4%. `q1` is new: it folds into plain relation rows, so what it gains is faster learning of plain facts. So no short nets on the server. 100 million positions, all at x3 and Z = 4, in this order: `d2`, `q2`, `q1`, `n2`, then `d2` at x1, four reads `d4`, `d1`, `d0`.
2 January, 02:45 UTC (coordinator): after `d4`, instead of `d1` and `d0`, `d2` on top of faster learning of plain piece facts (`+plain`: `--fac 1 --fac-plain --fac-rate 3`), against base+plain, which exists: `lin1r3` of the factored pairs, same data, recipe and seed. If `d2` keeps its lead there, its gain is not that head start.
The price: the controls no longer get a rate of their own, and x10 is untried on chess. If `d2` leads a control by less than the rule asks, or only just, that control is trained at x1 and x10 before anything is concluded. `choose.py` is not used.

**Promising:** `d2` gains at least 1.1% over the base on H3 and on V, **and** leads `q2`, `q1` and `n2` on both sets, the 95% interval of the difference on H3 above zero. Anything else chooses the next step and closes nothing:

| Outcome | Next |
|---|---|
| promising | second seed of `d2`, `q2`, `n2`; then `d4`, `w2`; the sums of the net's own relation rows instead of a table |
| `d2` = `q2`, both well over the base | the question does not matter as posed: several questions a side, questions that hold king and pawns only; go on with the cheaper `q2` too |
| `n2` as good or better | more plain lanes are the better use of the table: compare with them directly, and with a fixed control that learns to mix the same numbers |
| all gain little, but the plants are learned | q2 enters the wrong place: feed it into the free columns before their pairwise product instead of only into the head's 16 sums, with the same change for `n2` |
| `d2` still gaining on the controls from 12 to 100 million | length: 400 million, or a card arm |

**Before any closure** (owner's conditions and the audit): plants learned; rate, start and range swept; width 32, several questions a side, own table, two and four reads; the learned-mixing control; the free columns as the way in; a longer run if the gain grows with length.

**The heart of it: a question from the men, or a fixed one?** With a fixed question c the first read, c + W1 c, is a plain sum of 16 numbers a relation: ordinary lanes. Only the second read is a product: relations times relations.
So `q2` joins two linked relations, and `d2` can in addition carry a fact about the men (where the king is, which files have pawns) through both links. Expected: on a plant of two links alone a tie (so it was on `signed` at 4 million);
on `open`, which needs a third fact, `d2` ahead; on chess `d2` ahead by a few tenths of a percent at most, because the relations already name both men and both squares, and the head can still multiply the lanes of q0 with what comes out. 55% that the interval of `d2` over `q2` holds zero.
A tie is still a result: the board decides the connections through the matrices alone. And it is cheaper: W1 folds into 16 numbers a relation, so a relation's row has 272 numbers instead of 512, a changed relation moves 272 sums, and one of the two products a side (256 multiplications) goes away.

### Does it last? 400 million positions (reading fixed on 2 January, 02:30 UTC, before any of these nets)

Known by then, `madrid`, 100 million, H3 / V: `d2` +1.13 / +1.18%, `q2` +0.93 / +1.05%, `q1` +0.31 / +0.36%, `n2` +0.91 / +0.63%. The same night larger steps for the piece rows, +0.61% at 100 million, lost 0.33% at 400 million (`docs/factored-pairs-2027-01-01.md`, section 3): a small gain at 100 million can be a head start.
So on `nuremberg` (8 threads, `long.sh`): `d2`, `q2`, then `n2` if it ends before 07:30 UTC, each on 400 million positions of `train8`, seed 1, beside the finished control of that length, data and seed. Judged on H8 (H without the positions in `train8`) and V; H beside them.

| At 400 million | Reading | Next |
|---|---|---|
| `d2` keeps at least half (+0.56% on H8, +0.59% on V) and is above `q2` on both, 95% interval of that difference on H8 above zero | the idea lasts, question and all | seed 2 of `d2` and `q2` at 400 million; then width 32 and several questions |
| `d2` and `q2` both keep half, but `d2` has no clear lead | the reads last, the question does not pay | go on with `q2`, the cheaper form; `n2` at 400 million decides whether two reads beat a plain product of the same sums |
| `q2` keeps half, `d2` does not | the same, and the question hurts at length | `q2` as above; look at `d2`'s shrinking q0 before trying the question again |
| `d2` gains, but less than half | mostly a head start | no step towards the engine; the generous form (width 32, several questions, the free columns as the way in) at 400 million before anything is closed |
| no gain on H8 or on V | a head start | as the row above, once; if that gains nothing at 400 million either, propose closing to the owner |

One seed, and no `d2` at 100 million on `train8`, so a change from 1.13% mixes length with data.

### 400 million: read at 04:15 UTC, 2 January

`d2` +1.13 / +1.44%, `q2` +1.01 / +1.58% (H8 / V); the difference +0.12 [-0.04, +0.28] and -0.13 [-0.51, +0.23]. Second row: the reads last, the question does not pay. On with `q2`.

### Width (fixed before any of these nets)

Small nets flatter new inputs: three cheap inputs gained 2.1% at 256 columns and 0.45% in the full-width net, all pairs lost about two thirds. So the control and `q2` at its better rate at **512 columns**, 100 million, `train3`, seed 1 (`run4.sh`), on H3 and V.
With g256 and g512 the mean gains of H3 and V, and r = g512 / g256: if each doubling costs the same factor, a net of 1,024 columns keeps g256 x r x r. Above 0.6% there: worth a card arm. Between 0.3 and 0.6%: only if the engine's price is small. Below 0.3%: no card arm of this form.
If r is under one half, the prediction at 1,024 is under a quarter of the small net's gain, that is under about 0.3%.

**Expected** (guesses): `d2` +1.0%, `q2` +0.7%, `n2` +0.8%, `d0` +0.2%; 30% that `d2` is promising by the rule. Against it: 16 numbers cannot keep apart the men of a full board; larger heads have not paid here.

**Hours on `madrid`** (from the control's 27 minutes of training for 100 million and the ratio measured on the Mac; the first net will correct it): short runs eleven of about 10 minutes, 1.8 h; long ones about 50 minutes, `n2` about 70, 4.5 h. In all **about 6.5 hours**.

**Doubts known beforehand.** Larger steps for the net's own piece rows alone gained 0.5 to 0.6% in the factored-pairs study. So the lead of `d2` over `q1` and `q2`, which hold the same table or its folded form at the same rate, is what counts, not the gain over the base. One seed: the intervals speak for the positions, not for the luck of a training. The table is four times as wide as the net's own relation rows; faster learning of plain facts can look like a gain (the factored pairs' lesson), which is why all controls hold the same table at their own best rate.

## D. What the cheaper form would cost in the engine (on paper, 2 January)

**The form.** Fixed question: the first read folds, c + B1 c + sum over relations of (their W1 row x c), 16 numbers a relation; the second row keeps 256. So 272 bytes a relation beside the 512 that it has now, for the same 75,040 relations: 20.4 MB more in the net (19.2 and 1.2).
At each evaluation, each side: q1 = clip of 16 sums; one product of 16 x 16; then 32 numbers times the bucket's 32 x 16 matrix into the 16 sums of the head. Nothing new has to be found out about the board: the lists of changed relations exist.

**Basis, all measured before by others here** (`docs/attack-inputs-cheaper-2027-01-01.md`, branch `attack-cheap-0101`): 18.6 changed rows an update on bench positions, 13.6 in whole games, both sides together; 0.56 evaluations a node; the relations take 37% of the time a node on AVX2 (Broadwell) and 30% on AVX-512 (Zen 5),
of which waiting for rows 13.6 / 8.4, adding them 6.9 / 5.8, loading and storing the sums 4.8 / 1.5. A row is 512 bytes, 8 cache lines; 272 more bytes are 53% more.

| Percent of a node's time, estimated | AVX2 | AVX-512 |
|---|---|---|
| Waiting for 53% more bytes, if they lie behind today's row | 7 | 4.5 |
| Adding them | 3.7 | 3 |
| 272 more sums to load and store a side | 2.5 | 0.8 |
| Products: 2 x 256 + 512 multiplications, about 48 / 24 vector multiplications with their sums, 100 to 150 / 60 to 90 cycles an evaluation | 1.5 | 1 |
| **All, bench positions** | **about 15** | **about 9** |
| whole games (rows x 0.73) | about 12 | about 7 |

These are proportions, not measurements; each line may be off by half. At 1.1 Elo for 1% of time that is about 13 Elo (AVX2) or 8 (AVX-512) to win back before the first gain.
What a loss gain is worth: all pairs at 1/10 scale gave -0.51% of loss and +12.8 [+7.1, +18.5] Elo at 100,000 nodes, so very roughly 25 Elo for 1%. Then `q2` with a table of its own breaks even at **about 0.5% of loss on AVX2, 0.3% on AVX-512**, in the full-width net. Half of the time cost is the 256 numbers' way through the caches, not the arithmetic.

**Without a table: shared sums.** The engine holds the relations' 512 sums a side apart from the men's (`Extra` in `src/rel.rs`). Read 256 of them as the matrix W2, and 16 others (times a learned factor each) as the first read. Then no row grows, and only the products stay: **about 1.5% on AVX2, 1% on AVX-512**, 1.5 Elo; it breaks even below 0.1% of loss.
The price is paid in quality: the same rows must serve as ordinary columns and as a matrix. Whether they can is one small training: `s2`, the net's own relation columns read as the matrix, the table of its own left out. Two forms in between: 16 numbers of their own for the first read and the matrix shared (16 bytes a row: about 1 to 2% more); or the matrix from part of the columns that now go only into the activation.

## E. Plan for the card (a plan, no code)

**Arm.** `q2-s2`: the recipe of `pairs-s2` (wide pawn pairs, 1,024 columns, 1/10 scale, seed 2) plus the fixed question; control `pairs-s2`, as it is. In the form that the small nets choose: shared sums if `s2` holds, a table of its own if not.

**To build in `tools/nnue-trainer-cuda`** (shared matrices marked S, own table T):

1. *(T)* A second relation table with its moments. The kernels for relations (`rel_forward`, `rel_backward`, `rel_reduce`, `rel_adam`, `rel_catchup`) work on rows of any width, lists and plan are the same; call them once more with rows of 512 floats (or 272 in the folded form), into a buffer of sums of its own instead of the accumulators. 75,040 x 512 floats, three times: 0.46 GB, which fits.
   *(S)* Nothing of that: a pointer to the relations' sums before they join the men's, which the forward kernels now add in place: one more buffer.
2. *(both)* One kernel for the reads (batch x 2 sides: clip, matrix, clip, times the bucket's matrix) before `head_forward_g`; `head_forward_g` gets the 16 extra sums, as it has for the threat rows; it already keeps the slopes of these 16.
3. *(both)* One kernel for the way back: the slopes of q, of the sums (an outer product, 256 numbers a side), of c, b, the men's rows, U. *(T)* these feed the second `rel_backward`; *(S)* they are added to the slopes of the accumulators' columns before the existing one.
4. Small tables (men's 768 x 16, c, b, B, U) stepped by `adam_flat`; export through `dynamic.rs`, so that the files and the scoring are the CPU trainer's.
5. Host check as `NNUE_CUDA_AP_CHECK` has: every N-th batch done again on the CPU from the card's inputs, each stage compared; then a short training on both, from the same start, compared by outputs.

**Hours.** Building and checks about 4 to 6 hours of an agent's work without the card, then about half an hour on it. The arm: the 1/10 recipe takes about 2.8 hours on the card today; (S) perhaps 10% more, (T) 25 to 40% more: **3 to 4 hours**. Then the usual paired games.

**Risks.**
- The gain of small nets shrinks with width (factor 3 to 5 for other inputs). The run at 512 columns decides whether the arm is worth its night at all.
- The card trains from a warm start at a fifth of the rate (2e-4): a new part that starts at zero may need a rate of its own. A short trial at x1, x3, x5 first.
- Half precision in the card's forward pass: products of sums are more sensitive than sums. The reads should run in full precision.
- The engine's order of neurons (permuted for speed) must leave the shared 256 + 16 columns in a known place.
- Numbers near the byte limit: 0.06 to 0.09% at 127 after 400 million; longer training may press more against it.

## F. Results of the night, and the proposal (2 January, 07:40 UTC)

One seed everywhere; 95% intervals over the positions, not over the luck of a training. Gains over the control of the same width, length and data.

**100 million positions, 256 columns, `train3`**

| Net | H3 | V |
|---|---|---|
| `d2` x1 | **+1.32%** [+1.13, +1.50] | **+1.34%** [+0.90, +1.79] |
| `d2` x3 | +1.13% [+0.95, +1.32] | +1.18% [+0.65, +1.65] |
| `n2` x1 | +1.09% [+0.94, +1.23] | +1.00% [+0.64, +1.37] |
| `n2` x3 | +0.91% [+0.76, +1.07] | +0.62% [+0.26, +1.01] |
| `q2` x3 | +0.93% [+0.77, +1.08] | +1.05% [+0.66, +1.45] |
| `q2` x1 | +0.75% [+0.61, +0.89] | +0.60% [+0.24, +0.96] |
| `q1` x3 | +0.31% | +0.36% |
| `d4` x3 | +0.28% | +0.51% |
| `d2+plain` x3 over base+plain | +1.14% [+0.96, +1.30] | +1.19% [+0.73, +1.65] |

Each form at its better rate of the two: `d2` leads `q2` by 0.39 [+0.23, +0.57] on H3 and 0.29 [-0.14, +0.70] on V, and `n2` by 0.23 [+0.07, +0.40] and 0.33 [-0.05, +0.73]. By the rule of section C: promising on H3, and ahead on V without certainty.
The better rate was picked on the same positions that judge it, which flatters all three a little.

**400 million, `train8`, all at x3:** H8 / V: `d2` +1.13 / +1.44%, `q2` +1.01 / +1.58%, `n2` +0.78 / +1.22%. The gain lasts. `d2` and `q2` tie there.
**So "the question does not pay", read at 04:15, holds for x3 only.** `d2` at x1 was not trained at 400 million; until it is, the question is open.

**512 columns, 100 million, `train3`:** `q2` x3 +0.52% [+0.37, +0.65] on H3, +0.68% [+0.37, +0.98] on V.
Mean gain 0.99% at 256 columns, 0.60% at 512: r = 0.61, more than half. At the same factor once more, 1,024 columns keep **about 0.36%**. That is one step drawn out from two points of one seed; the intervals allow roughly 0.1 to 0.8%.
By the reading fixed beforehand this lies between 0.3 and 0.6%: a card arm only if the engine's price is small.

**Against the price (section D):** a table of its own breaks even at about 0.5% of loss on AVX2 and 0.3% on AVX-512. So `q2` with its own table would about break even at best, before any work on its speed. Shared sums break even below 0.1%.

**Proposal**

1. **Shared sums first, no card arm yet.** At 512 columns the net's own relation columns are 256 sums: exactly one 16 x 16 matrix. Train at 512: `s2`, two reads through that one matrix with the question from the men (16 more lanes of the men's sums, no table); and the same with a matrix table of its own, to see what sharing costs.
   The control and `q2` at 512 are there. At 1,024 columns the 512 sums are two matrices, the form that the idea started from, and with no second table the cheaper question of `q2` saves nothing: `d2` comes back.
   Goes on to the card if `s2` keeps at least half of `q2`'s 0.60% there. About 1 day with the code (half of it training on one server).
2. **`d2` at x1, 400 million**, beside the finished control: is the question worth anything at length? About 1 hour on `nuremberg`.
3. **Of the other steps, several questions a side first:** with shared sums a further question costs one more product and 16 lanes, no row grows, and 16 numbers for a whole board are the narrowest place of the design. Then four reads at x1 (one net; x3 drove a quarter of the numbers to the clip). Width 32 last: it takes four times the sums, which cannot be shared.

**Doubts.** One seed, and the differences between the forms (0.1 to 0.4 points) are of the size that a second seed can turn. `n2` is close to `d2`, and a fixed control that learns to mix the same numbers has not been tried. The price is paper.

## G. Shared sums (from 2 January, 07:45 UTC; written before any net of 100 million)

**Form** (`tools/nnue-trainer/src/shared.rs`, `--shared R`). At 512 columns the relations feed 256 columns; their sums S of a side, without the men's share, are one 16 x 16 matrix. Read r has W_r = B_r + A_r x S, number by number, A_r and B_r learned constants. q0, clips, rounding and the way into the head as before.
The relations' rows get slopes from both their uses. No table is added: 35 KB of numbers in all.

| Arm | What |
|---|---|
| `s2` | two reads, the question from the men |
| `f2`, `f1` | two reads, one read from a fixed question; `f1` measures what the raw sums gain by reaching the head past the activation |
| `p2` | the plain product of matching entries: y_i = sum of C_ij clip(W_0[i,j]) clip(W_1[i,j]); the second factor from S[k + 37 mod 256], because S[k ^ 128] would repeat the net's own products (review). At x10, its better rate in the reviewer's short nets |
| `l2` | `s2` in a lean form: W_r[i,j] = a_r[i] c_r[j] (B[i,j] + S[i,j]); an engine keeps B in the sums, and nothing has to be built at an evaluation |
| `t2`, `t4` | two and four questions a side; later |

Judged as in section C, on H3 and V. Seed 2 for the control, the best read form and `p2`. **Registered by the coordinator:** to the card if the shared form keeps at least 0.30% at 512 columns on H3 and V together over two seeds, and its measured time leaves at least 3 Elo at 1,024 by the trend of section F.

**Price, measured** (branch `dynamic-price-0102`, never to be merged): main's engine does the work with random numbers and adds zero, so all modes search the same tree (checked). 60 positions of whole games, 30,000 nodes each, processor time, one program, `madrid` (Ice Lake, AVX2), 95%:

| Two runs | 16 rounds | 20 rounds |
|---|---|---|
| null (the same mode again) | -1.1% [-2.1, -0.0] | +0.3% [-0.9, +1.5] |
| **two reads** | +7.5% [+6.2, +8.8] | **+7.7% [+6.3, +9.2]** |
| one read | +5.6% [+4.4, +6.9] | |
| two questions, two reads | +10.0% [+8.8, +11.1] | |
| four questions, two reads | +14.0% [+12.3, +15.7] | |
| **lean, two reads** | | **+5.5% [+4.2, +6.9]** |
| lean, one read | | +4.1% [+2.6, +5.8] |
| lean, two questions, two reads | | +7.6% [+5.8, +9.5] |

**So the paper's 1.5% was wrong by a factor of four to five.** A lean read costs about 1.4%; about 2.7% is there before the first read: the men's lanes, which here are updated apart from the accumulators with two rows from a table of their own, and the last matrix. Not measured apart yet; built into the accumulators the first should cost little. AVX-512 not measured.
By the trend, 0.30% at 512 is 0.18% at 1,024, about 4.5 Elo at fixed nodes, against 6 Elo for 5.5% of time. **To leave 3 Elo at today's measured price the lean form needs about 0.6% at 512 columns; at 4% of time about 0.5%.**

### The price by parts (`canada`, Broadwell, AVX2, 24 rounds, 2 January, 10:49 to 11:05 UTC)

| Mode | Percent of time |
|---|---|
| null | -0.2 [-0.9, +0.4] |
| the call and the made-up row numbers, no work | +0.0 [-0.7, +0.8] |
| two lean reads alone, both sides | **+2.5 [+1.6, +3.4]** |
| reads and the last matrix | +3.7 [+2.7, +4.7] |
| reads and the men's lanes | +4.3 [+3.5, +5.2] |
| all of the lean form (as on `madrid`: 5.5) | +5.4 [+4.3, +6.3] |
| **lanes read from the accumulators, last matrix in bytes like the head's other inputs** | **+4.2 [+3.3, +5.1]** |
| the form with its own A and B for each read (`s2`; `madrid`: 7.7) | +10.1 [+9.0, +11.2] |

**What the 2.7% before the first read were:** the men's lanes kept apart from the accumulators (1.0 to 1.8%: a load, two rows, a store, and the reads wait for them) and the last matrix (1.1 to 1.2%). Nothing is lost in the call, in a second pass over the sums or in conversions.
With the lanes as 16 more columns of the accumulators only their share of those updates is left (16 of 1,024 columns; not measured, of the order of 0.3%). Floor of this form: 2.5% for the reads; **believed when built in: 4 to 4.5% on AVX2**, 4.4 to 5 Elo. Building A_r x S + B_r for each read costs another 4 to 5 points: **only the lean form can go into an engine.**
AVX-512 is not measured yet. The differences between modes are of the size of their intervals.

## H. Shared sums: result and decision (2 January, 13:00 UTC)

512 columns, 100 million, `train3`, seed 1, against the control, 95% over the positions:

| Net | H3 | V | `s2` over it, H3 | `s2` over it, V |
|---|---|---|---|---|
| **`s2`** two reads, question from the men, shared sums | **+0.58** [+0.44, +0.70] | **+0.76** [+0.47, +1.08] | | |
| `q2` x3, fixed question, a table of its own | +0.52 | +0.68 | +0.05 [-0.09, +0.20] | +0.08 [-0.29, +0.47] |
| `p2` x10, plain product | +0.35 | +0.35 | +0.22 [+0.09, +0.36] | +0.41 [+0.07, +0.74] |
| `f2`, fixed question | +0.31 | +0.50 | +0.27 [+0.15, +0.40] | +0.26 [-0.06, +0.59] |
| `f1`, fixed question, one read | +0.17 | +0.05 | +0.41 [+0.26, +0.55] | +0.71 [+0.40, +1.01] |
| **`l2`**, the lean form | **+0.26** [+0.13, +0.40] | **+0.16** [-0.15, +0.45] | +0.32 [+0.18, +0.45] | +0.60 [+0.24, +0.94] |

`s2` against `f2` is the only clean test of the question at this width. `s2` against `q2` changes the question as well as the sharing (audit), so "sharing costs nothing" in the state above is too strong: `d2` at x1 with its own table was never trained at 512.

**The registered rule.** Mean gain of H3 and V; 61% of it kept per doubling of the width (section F, one seed, two points); 76 Elo for a doubling of time; 25 or 10 Elo for 1% of loss (two calibrations by games).

| | mean at 512 | at 1,024 | Elo at equal nodes, 25 / 10 | time, AVX2 | Elo it costs | left |
|---|---|---|---|---|---|---|
| `l2` | 0.21% | 0.13% | 3 / 1 | 4.2% (proxy) | 4.5 | -1 / -3 |
| `s2` | 0.67% | 0.41% | 10 / 4 | 7.7% (`madrid`), 10.1% (`canada`) | 8 to 10.5 | +2 to -0.5 / -4 to -6 |

`l2` misses the 0.30% (one seed). `s2` passes it but does not leave 3 Elo. **No variant goes to the card, and no second seed is spent.** Parked.

**What reopens it**
1. **A form between the two:** one matrix for both reads, W = B + A x S with a full A, B kept in the sums, and the 32 factors a read of `l2`. One multiplication a vector is added to the lean price: a guess of 5.5%, 6 Elo. It must then keep about 0.6% at 512 columns, nearly all of `s2` (at 25 Elo). Odds 15 to 20%. About 1.5 hours of code, 10 minutes of price first, then one net of 55 minutes.
2. `s2`'s price built into the engine at 6% or less, lanes and last matrix included. The proxy's 7.7% has up to 1.2 points of those in it.
3. A matched test by games that shows 25 Elo or more for 1% of loss for this kind of gain.

**Promised steps that were not done** (owner: not to be dropped on a first screen; one seed, 100 million, 512 columns, `madrid`)

| Step | Code | Training | Added time in the engine |
|---|---|---|---|
| two or four questions a side (`t2`, `t4`) | there, tested | 1 hour each | about 2 to 2.5% for the second, 6.5% for four (`madrid`) |
| four reads at x1 (`s4`; `d4` was only tried at x3, where a quarter of its numbers stood at the clip) | there, tested | 1 hour | about 3%, from 1.4% a read |
| width 32 | own table only (`w2`); shared it needs 1,024 sums | 1.5 to 2 hours at 256 columns | not measured; four times the products |
| a fixed control with learned mixing; the result fed into the free columns before the product | not written | half a day each with the code | not known |

Also open: `s2` at 400 million (`d2` x1 grew from +1.32 / +1.34 to +1.40 / +1.88% there, other data), a second seed of anything, AVX-512, 1,024 columns (two matrices instead of one).
All of them add time to a form whose time is the problem, except the longer training. So they are quality questions: worth doing if a net may be slow (scoring positions for training data), and not for the playing net before point 1, 2 or 3.
