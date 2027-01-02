# Credits and attribution

Rustduck is an independent engine, and its code was written for this project. As far as our reviews have found, no
released version contains code copied from another chess engine. Because most of it was written by AI coding agents,
we also checked the numeric values in the search against published work and public engines; a few were found to match
another engine's, and each is listed below with what we did about it. Where a technique or a numeric constant comes from published work
or another engine, it is credited here; [`docs/provenance-review.md`](docs/provenance-review.md) records what was checked, what was
changed and what is still open. Several search features follow designs that many engines share, the best known
being Stockfish's. AI agents know these designs from their training; where a feature follows one, we say so
here. Other engines are used as opponents in tests (see "Testing" below), and we
have surveyed which network shapes they use, a general question ([19 November](docs/peer-analysis-2026-11-19.md)).
If you believe something is missing or wrong, please open an issue.

## Ideas and published methods

- **Alpha-beta search and its standard refinements** (principal variation search, transposition tables,
  null-move pruning, late move reductions, futility pruning, singular extensions, ProbCut, killer and
  history heuristics, static exchange evaluation, quiescence search): decades of published computer-chess
  research, much of it collected on the [Chess Programming Wiki](https://www.chessprogramming.org/).
- **ProbCut**: Michael Buro, 1995 ([wiki](https://www.chessprogramming.org/ProbCut)). Ours follows the form common in
  chess engines and best known from Stockfish: strong captures only, a quiescence check, then a search about
  four plies shallower. It was written from general knowledge of that design, in our own code; its margin is
  tuned by our own SPSA.
- **Singular extensions**: Thomas Anantharaman, Murray Campbell and Feng-hsiung Hsu, 1988. **Multi-cut**: Yngvi
  Björnsson and Tony Marsland ([wiki](https://www.chessprogramming.org/Multi-Cut)). Ours follows the common
  Stockfish-style form (search the node again without the table move), with the negative extension
  described [on TalkChess](https://talkchess.com/viewtopic.php?t=82750); see also the parameters below.
- **Piece-square tables of the hand-written evaluation** (the fallback, `UseNNUE=false`; the network does not use
  them): the first version's middlegame tables were those of Tomasz Michniewski's
  [Simplified Evaluation Function](https://www.chessprogramming.org/Simplified_Evaluation_Function). Since
  30 October 2026 the engine uses values fitted to our own positions, with those tables as the starting point.
- **Static exchange evaluation**: the swap-list algorithm described on the
  [Chess Programming Wiki](https://www.chessprogramming.org/SEE_-_The_Swap_Algorithm).
- **Threat-escape bonus** (quiets that take a piece away from a cheaper attacker are tried earlier): known from
  Stockfish 15-16; own code, one tuned bonus.
- **Opponent's clock in time management** (think longer when ahead on the clock): current Stockfish also uses the
  clock difference; our formula and its limits are our own.
- **Threat-aware history** (quiet-move history indexed by whether the move's from- and to-squares are
  attacked) and the bounded "gravity" history update: published ideas used by several open-source engines
  (we have not established who first published the threat-indexed form; corrections welcome). Our tables,
  update rule and the way search reads them are our own (see `docs/provenance-review.md`).
- **Transposition-table replacement**: the age-penalised, depth-preferred scheme is textbook. Its same-key slack of 4 plies
  matches Stockfish's value and was kept after our own Elo grid found 2 and 6 no better; its age weight
  (10) comes from that grid (see `docs/provenance-review.md`, items 2a-2c).
- **Singular extension parameters**: the technique is textbook (see above). All six originally matched one
  public engine's code of about 2020. In 1.1 two of them have moved by our own SPSA: the margin (from 2 to 1.81 cp per
  ply of depth) and the minimum depth (from 8 to 7). The other four have their original values: TT-depth
  requirement (3 plies), verification depth, multi-cut return and negative extension (1 ply). We measured these four
  one at a time in our own grid. Rustduck 1.0 shipped the first two of the four changed; both changes were undone
  after longer tests of the groups they belonged to (`docs/provenance-review.md`, items 3d, 4l, 5a, 5g and 5h).
- **Double singular extension** (new in 1.1: two plies instead of one when every alternative is far worse): a publicly
  described refinement used by several open-source engines (we have not established who first published it). Our limit on
  such extensions along one line is our own, and the margin came from our own counts and tuning.
- **Correction history** (learned corrections to the static eval, keyed by slices of the position): a
  publicly described technique used by several open-source engines (we have not established who first
  published it; corrections welcome). Our tables, update rule and SPSA-tuned weights are our own
  (`docs/provenance-review.md`, item 4h).
- **A package of small search rules** (`src/switches.rs`, all off by default): late move pruning at more depths and by
  whether the eval improves, a history keyed on the side's own last move, one for the first plies, a history taught by
  the change of the eval, a deeper null move far above beta, more reduction after a capturing table move, credit for table
  cutoffs, a correction by the last two moves, and a smaller reverse futility margin when the opponent's last move made his
  own static eval worse ("opponent worsening") are publicly discussed ideas in several forms; a reverse futility margin by
  history is described on the [Chess Programming Wiki](https://www.chessprogramming.org/Reverse_Futility_Pruning). We
  have not established who first published them. Forms, sizes and code are our own.
- **Remembering that a position was on the principal variation** in its hash entry, and reducing its moves less:
  a publicly described idea used by several open-source engines; the terms and values are our own.
- **NNUE** (efficiently updatable neural network evaluation): Yu Nasu, 2018. The overall network shape follows common
  practice; the kernels and the trainers (`tools/nnue-trainer*`) are our own; training data is listed under "Training data" below (see `docs/nnue.md`).
  Methods we use that are common in current NNUE engines: king-bucketed and factorised inputs, clipped and
  squared-clipped activations (SCReLU), pairwise products of the accumulator halves, a sparse first layer, output
  buckets, and the accumulator refresh cache ("finny tables", generally attributed to Finn Eggers of Koivisto).
  In 1.1 one of the 16 neurons of the first small layer goes straight to the output instead of a separate linear output;
  that split is known from Stockfish's networks.
  Many of them are described with [Stockfish's nnue-pytorch](https://github.com/official-stockfish/nnue-pytorch/blob/master/docs/nnue.md).
- **Material experts in the network's input layer** (after 1.0): the idea comes from the public write-ups of
  [Triumviratus](https://github.com/Tors3/Triumviratus) 8.0 (input weights chosen by the material on the board) and
  8.1 (chosen separately for each side, by the material it faces), and splitting those sets by whether the side faces a
  queen follows its 9.0. The implementation, the other material boundaries, the training and the comparison of several
  layouts in games are our own.
- **Skipping training positions whose game result contradicts the score**: the idea is known from nnue-pytorch; our
  formula is a different one.
- **Upcoming-repetition (cycle) detection with cuckoo tables**: Marcel van Kervinck's published method.
  `src/cycle.rs` is our own implementation from the published description (see its header).
- **Syzygy endgame tablebases**: format and tables by Ronald de Man. `src/syzygy.rs` is a clean-room
  prober written from public prose descriptions and experiments, not from any existing prober's code;
  how each detail was established is in `docs/syzygy-format.md`. The tablebase files themselves are not
  part of this repository.
- **SPRT and SPSA**: the sequential probability ratio test (Abraham Wald) with the pentanomial game-pair
  model popularised by distributed engine testing, and simultaneous perturbation stochastic approximation
  (James Spall) for parameter tuning; our implementations are in `scripts/` and `.github/workflows/`.

## Training data

NNUE training data comes from two sources (from gen 14, December 2026; earlier nets used only the first):

- **Our own self-play**, generated by Rustduck (`src/datagen.rs`).
- **Leela Chess Zero training data** (the test80 run, 2024), via the
  [linrock/test80-2024](https://huggingface.co/datasets/linrock/test80-2024) binpacks. The Lc0 training data
  collection is made available under the [Open Database License 1.0](http://opendatacommons.org/licenses/odbl/1.0/);
  rights in its individual contents are under the
  [Database Contents License 1.0](http://opendatacommons.org/licenses/dbcl/1.0/)
  ([licence file](https://storage.lczero.org/files/training_data/LICENSE.txt)).
  **Notice:** the embedded network (`net/nnue.bin`) from gen 14 on is a Produced Work, trained in part on the
  Leela Chess Zero training data, which is © its contributors and used under the ODbL.

The trainer, the data format conversion and the training recipe are our own.

## Testing (used, not distributed)

- [fastchess](https://github.com/Disservin/fastchess) runs the games in our GitHub Actions tests.
- Opening positions for tests: `UHO_Lichess_4852_v1` from
  [official-stockfish/books](https://github.com/official-stockfish/books), downloaded at test time.
- Rating anchors: the engines listed in `scripts/anchors-elite.json` and `scripts/anchors.json`, built from
  their own repositories at test time, with ratings from the [CCRL](https://computerchess.org.uk/ccrl/)
  Blitz list. Thanks to their authors and to the CCRL testers.
- The [Lichess tablebase API](https://tablebase.lichess.ovh/) served as an oracle when validating our
  Syzygy prober.

## Deployment

The Lichess bot (`deploy/lichess-bot/`) runs Rustduck behind
[lichess-bot](https://github.com/lichess-bot-devs/lichess-bot), which is downloaded when the image is
built and is under its own licence; it is not part of this repository.
