# Three bets after the six, 1 January 2027

**First choice — learn functions of whole chess lines and compile them into small tables.** Run a CPU cost screen before buying training. Second choice is training the existing evaluator on decisions at search thresholds. Third is a cheaper way of conditioning the evaluation on pawn structure. None has an Elo result. Leave the current pawn-pair and file comparisons alone.

Why this order? In the [evaluation swap](https://github.com/dukky/rustduck/blob/06bdaa25/docs/net-gap-2026-12-31.md) there was +111 [98,124] at 100k nodes, with no charge for the stronger evaluation. That establishes room for better evaluations, not a forecast for any feature. The attack inputs already delivered about +56 at equal nodes. [Attack processing](attack-inputs-cheaper-2027-01-01.md) now takes about 37% of total AVX2 time per node, including roughly 14 percentage points waiting for rows. A representation that can eventually replace work has two ways to win. An extra evaluator has to pay its whole bill.

## 1. Whole lines as learned inputs

[Rapfi](https://arxiv.org/abs/2503.13178) demonstrated in Gomoku that a learned pattern encoder can be distilled into tables and updated incrementally. [Othello n-tuples](https://arxiv.org/abs/1406.1509) provide an older comparison. [LUT-NN](https://arxiv.org/abs/2302.03213) explores learned table lookup for neural inference. Chess has more piece types, blockers, captures and irregular moves. The transferable trick is to choose a small discrete input domain **before** training, so the expensive part can be evaluated for every input offline.

Imagine a rook facing a friendly blocker, then an enemy pawn and a rook behind it. Moving the blocker can expose a capture, an exchange and a newly defended square together. Today's attack rows name direct contacts. A through-blocker row adds another contact. A line encoder can assign a different vector to the whole configuration, including empty distances and the order of the men. Its biggest liability is losing distinctions between pieces. Keep the existing piece and attack inputs for the first comparison.

### A concrete design

- Start with ranks, files and diagonals of length at least three. Encode each square as empty, white ordinary, black ordinary, white aligned slider, black aligned slider. Alignment means rook or queen on an orthogonal line, bishop or queen on a diagonal. Skip lines without an aligned slider in the first version. Use a fixed board orientation and distinguish lengths. The raw integer key changes by adding the change in each square's digit times its place value.
- During training use a shared small nonlinear encoder over the digits. Train jointly with the existing value task. Export its complete quantized mapping by enumeration. Try an unrestricted table with the same inputs as a control for whether training the encoder helps rare patterns. There is no nearest-neighbour search at runtime.
- Give each line a short vector, initially 16 signed bytes, summed in wider lanes. Keep file, rank and diagonal pools separate. Feed these to the small layers alongside the existing activations. Supply colour orientation consistently for both perspectives. First test a shared table. A second design would split out king presence or use exact piece identities on short segments if the collapsed classes lose too much. Four exact squares have only 13⁴ = 28,561 patterns.
- Update the union of lines through changed squares when materializing an evaluation. A two-square move touches at most eight lines, often fewer. Count captures, en passant, promotion, castling, delayed updates and undo. Verify against a full rebuild including null moves, transpositions and colour reversal. No value may depend on the path. Budget reads of both old and new entries.
- **Scale route.** First add the short vectors. Then test replacing only the sliding attack rows, retaining the other relations. Compare against simply dropping those same rows. Do not assume one can remove all 37% of relation work. A table limited to five states cannot reconstruct every attacker and victim identity.

### What the archive says

I counted patterns in 10,039 selected tree positions from 500 opening IDs (the [mistake study](https://github.com/dukky/rustduck/blob/b7779954/research/bet-mistakes-1231/confirm.py), at least eight pieces and judge mean between .05 and .95). Only board placement and opening ID entered the count. ID 0–249 supplied the vocabulary, 250–499 the check. This is a reused diagnostic set. Choose any production vocabulary on permitted training data only.

| Lines with an aligned slider | Occurrences | Distinct across both halves | Second-half occurrences seen in first |
|---|---:|---:|---:|
| Ranks | 28,232 | 5,224 | 82.56% |
| Files | 30,408 | 3,798 | 90.52% |
| Diagonals | 55,794 | 4,915 | 92.71% |
| Shared vocabulary | 114,434 | 11,804 | **91.46%** |

51,705 lines had at least two occupied squares in one direction from a slider, about 5.15 per position. These are opportunities to see past a blocker. They are not all useful tactics. Just the most frequent 4,096 patterns in the first half covered **85.43%** of occurrences in the second. That is frequency coverage, not cache hits or share of useful information. Rare configurations may decide the game.

The dense table has 5³ + … + 5⁸ = 488,250 entries, **7.45 MiB at 16 bytes each**. Try that first. The 4,096 most frequent vectors occupy 64 KiB, but a dense two-byte index adds 954 KiB and another dependent read. Prefer a direct array unless measurements say otherwise. A frequent-only version needs an explicit fallback and a separate rare-position report.

Reproduce with [line_patterns.py](../scripts/diag/line_patterns.py). From the existing study's tree.npz in bet-mistakes-1231-data.tgz, emit the o and f arrays in archive order, one opening ID, a tab and the FEN per line, to standard input. No labels, fitting or engine runs required.

### Kill it cheaply

1. **Price the real update.** In a research build use a populated table and consume the sums in an observable checksum, with search unchanged. Compare interleaved, identical-node runs on full-game positions on AVX2 and a modern desktop. Include position updates, reading vectors, accumulator storage, cache pressure and the head. If additive cost exceeds 5%, skip the additive GPU trial unless a measured replacement path pays the difference.
2. **Check information.** On fresh own positions compare the same head with direct relations, plus line vectors, plus scrambled lines preserving counts and length, and plus the same number of extra ordinary channels. Include explicit through-blocker features as a rival. Require the screen to see a known feature gain when that feature is withheld. Measure quiet positions and actual search nodes separately. A frozen head test alone cannot close joint learning.
3. **Test in games.** If promising, one 1/10 paired training comparison with identical data, steps, seed and baseline including accepted pawn inputs. Screen fixed nodes and time separately. At 76 Elo per doubling the time penalty is roughly 76 log₂(1 + fractional overhead). At 3%, 5%, 12% it is 3.2, 5.3, 12.4 Elo. For a **+20 timed** candidate with 5% cost look for about +25 at fixed nodes. This is a planning assumption, not a conversion of validation loss. Confirm with another seed and the normal timed gate. For a leap-sized +50 at 5% the burden is about +55 at fixed nodes. Only the attack-input change has supplied comparable evidence here.
4. If the replacement is attractive, measure what disappears. For example, removing half of the 37% and spending 6% back would save 12.5% overall, about 15 Elo at the same slope before quality changes. This is a scenario, not a measured removable share.

## 2. Train for the decision a leaf changes

The [value study](https://github.com/dukky/rustduck/blob/845dfa20/docs/value-more-2026-12-30.md) found +130 ±28 from fixing missed cutoffs with a free helper at 5k nodes. Correcting just the returned score gave −20 ±28. Its attempted shortcut lost 20 Elo. The prize is conditional on free search, at a short budget. [Bootstrapping from game tree search](https://papers.nips.cc/paper_files/paper/2009/hash/389bc7bb1e1c2a5e7e147703232a88f6-Abstract.html) and [decision-focused learning](https://arxiv.org/abs/1710.08005) suggest a different training objective.

Keep the ordinary value output. During training only, additionally penalize it when it falls on the wrong side of thresholds the engine actually faced. Record the real decision after all offsets, with enough information to translate the threshold back to the net's scale. Sample both cuts and continuations before seeing outcomes. Get independent deeper own searches with the shortcut under test disabled there. Use only resolved inequalities, accounting for bound direction. Give uncertain near-ties little weight. First use positions without a sound capture. Split by game. Do not feed beta to a cached static evaluator.

The essential control is ordinary value training on **exactly the same new labels** plus a matched arm with thresholds shuffled within comparable score and phase bands. Keep the original value loss dominant and check calibration. If real thresholds do not beat both controls in games, stop. A second classifier or lower cut error alone would repeat old failures. Upside is zero extra inference. Downside is expensive search labels and feedback from one search policy. This is my second choice, with less confidence than the line experiment.

## 3. Cache a neural description of part of the board

The [cheap-input list](https://github.com/dukky/rustduck/blob/bac14db4/docs/cheap-inputs-2027-01-01.md) already covers a pawn network and scaling the head. [Pawn and king networks](https://talkchess.com/viewtopic.php?p=861688) have chess precedent. The variation worth testing is **regional reuse**. Learn one shared encoder of a wing's pawns. Cache its output under the full local pawn bitboards, combine both wings in a small layer, and let it modulate how the current piece features are read, as in [FiLM](https://arxiv.org/abs/1709.07871). A king move should change the cheap query, without invalidating the expensive pawn representation.

Within opening IDs in the same sparse archive, repeats after the first occurrence were 6.53% for pawns and kings together, 12.57% for all pawns, 32.83% for a–d and 33.15% for e–h. Two queries can cost more than one. These are neither consecutive traces nor actual hit rates. Compare live misses per evaluated node for both designs and price the memory. If a miss costs half a node and the total allowance is 4%, two wing lookups need a mean hit rate above 96% even before lookup and mixing costs. Reject on price first. Compare against the actual pawn pairs and file baseline. The boundary between d and e is a likely weakness.

## Priority

Run the line cost probe first. Keep the threshold experiment for an own-data generation window and the regional cache idea with the cheap-input work. These are proposals only. No machine time reserved, and no change to the current runs.
