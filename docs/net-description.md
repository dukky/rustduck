# One description of the net

A net's shape is written down once, as text, in `net/desc/NAME.net`, with its king map in `net/desc/NAME.map`. `scripts/netref.py` evaluates positions from that text and the net's file: slowly, plainly, in Python's standard library.
The engine's and the trainers' fast evaluations stay hand-written and are compared with it; the graphics card's is made from the description (engine-learning, `experiments/gpu-search/cuda/NETCARD.md`). Nothing here is part of the engine's build.

## What it is for

- **A net file does not say which king map it was trained with, nor whether it has a linear output.** Four of our maps have 64 blocks and give files of the same size. A description holds the net's sha256, so the pair cannot come apart later.
- That does not help if the pair was wrong from the start, or if the engine and the trainer were both given the same wrong name: they then agree with each other. So `check` also asks the weights. **A row that training never met keeps the value that all blocks started from.** In every
  block the own king's rows of squares outside that block, and the rows of opposing pieces that its band rules out, must still have it.
- A fault shows at the first of these stages that differs: rows switched on, sums of the first small layer, linear output, score before rounding, score.

## Use

    python3 scripts/netref.py check net/desc/shipped.net net/nnue.bin
    RUSTDUCK_POINTS=/tmp/p.txt RUSTDUCK_POINTS_N=5000 cargo test --release net_points -- --ignored
    python3 scripts/netref.py compare net/desc/shipped.net net/nnue.bin /tmp/p.txt
    python3 scripts/netref_faults.py desc net/desc/shipped.net net/nnue.bin /tmp/p.txt --every 5

`netref.py` without arguments lists the rest. The trainer: `scripts/diag/net_points_trainer.py` lets a copy of the CPU trainer print its rows; then `fen-eval`, then `netref.py trainer`. The card's kernel on a CPU: engine-learning, `experiments/gpu-search/cuda/netcard.sh exact`.

## A change of shape

| Change | In the description | By hand besides |
|---|---|---|
| Width of the relations, 256 or 512 | the `columns` of `relations` | engine: nothing (`rel.rs` reads it from the file); card: nothing |
| 1,024 columns instead of 1,536 | `columns`, and the columns of `pieces` and `relations` | engine: nothing by hand (`netloop.py embed --hidden 1024` sets `H` and the neuron order; `net/desc/h1024.net`); card: nothing |
| Another king map | a `.map` file | engine and trainers: their tables; card: nothing |
| Small layers' widths, linear output, last neuron straight through | one word each | engine: constants, up to 32 wide; card: nothing, up to 32 wide |
| Another numbering of rows, or a set made of pairs of pieces | `order`, `victims` | every program; the card's generator refuses it |
| A new kind of input or layer (`wide` rows into the first small layer, for example) | a new line, and a function of 20 to 40 lines in `netref.py` | every program |

## How close the trainer comes

The trainer computes the same function in floats. Against the reference **before rounding**, 5,001 positions a net (28 December, CPU trainer): nets without a linear output at most 0.009 centipawns off (mean 0.0003), nets with one at most 0.026 (mean 0.012), because the engine cuts that sum to a whole
number and the trainer does not (up to 0.0245). Limits of 0.02 and 0.05 would hold. The test `head_matches_trainer_fixture` compares after rounding and allows a mean of 1, 3 for 95% and 10 at most: a product rounded with 255 instead of 256 passes it (mean 0.18, 95% within 0.77, most 4.2 on its 2,000 positions).

## What the weights cannot show

Where a band of material begins (29 instead of 28, say), rounding, clamps and the numbering of relations. Those need positions evaluated by a program that is known to be right, or the trainer. The check of the map has been tried on seven nets of two maps (`kb16m-s4`, `kb64-a`), each time against four maps: only the right one fitted.

## What it leaves out on purpose

Neuron order, memory layouts, how accumulators are updated, vector code, training, speed. Tests that updates equal a rebuild stay where they are; `net_points` walks through games, so it sees faults of updates, but it does not look for them everywhere.

## How independent it is

The king map's numbers were copied from `src/nnue.rs` by a script. The rules of the relations come from `docs/net-inputs-1226.md` (branch net-inputs-1226): which pairs count, seen from which side, which columns, how many rows. **That text does not give the order of the rows,** so the order
(attacker's side, kind, from, to, victim's side, kind) had to be read from the engine and the trainer. The reference numbers rows by listing every pair that exists in that order, and finds attacks by walking over the board; the engine works out its numbers with bit counts. The float steps' order
is the engine's `rest`: it is part of the definition, as another order gives other last bits.
