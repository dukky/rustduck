# Pawn pairs and inputs through one blocker in one net (1 January 2027)

Branch `pairs-xray-0101`. Question: what goes into the next full-size net? One 1/10-scale arm, `both-s1`: pawn pairs on 64 of the 256 free columns of each half, and triples through one
blocker, both beside today's relations. **Nothing is trained, merged or queued.**

Alone, 1/10-scale nets at 100,000 nodes: pawn pairs on all free columns +16.1 [+10.2, +21.9], triples +9.2 [+3.4, +15.0] (`docs/pawn-pairs.md`, `docs/pawn-pairs-speed.md`, `docs/xray-inputs.md`).

## Answer on cost

@COST@

## What the branch is

`cheap-inputs-cuda-0101` (pawn pairs on any number of columns and the facts of files, in engine and trainers) merged with today's main, plus the triples' engine from `xray-inputs-1230`. The trainers
of both branches come from one source, so only the rule "pairs or triples" had to go.

- **File of rows:** relations, triples, pairs, facts of files, in this order, each but the first optional. The number of rows tells which (12 combinations, all different). Header byte 5 holds the
  narrower widths: pairs in its low half, triples in its high half. Old nets load as before; a build without the rows refuses such a net with a message, and pays nothing for them.
- **Trainers:** `--xray`, `--pawn-pairs near`, `--pair-cols 64` now go together; new `--xray-cols 64|128`. Third switch, off: `--hot files`.
- **Finding the triples** was made over: only sliders that saw a changed square are looked at, found with the vector code of the attack sets, and no branch depends on what changed.

## Which columns the triples feed

**The relations' columns, all 512, as in their own arm.**

- **Cost.** There their rows go through the relations' pass over sums that are loaded and stored anyway. On the columns that the narrower pairs leave free they would need sums of their own: 384 more
  values a side, for every position, to load, store and add at the activation, as their sums change with nearly every move and no table of structures can hold them.
- **16 bits.** There is room: the bound over all positions is 23,141 of 32,767 for the trained net of the triples' arm (`xray-s1`); 14,326 for its control, 14,356 for `pairs-s1`. The embedded full-size net
  stands at 30,674 without triples, so **a full-size net with them may fail the bound**. It is a bound, not a value that occurs, and the test in `src/rel.rs` says so at once. The way out is `--rel-clip` lower for that run or a
  tighter bound; to be settled with the trained arm before the full run.
- **Evidence.** The +9.2 was won there.

Free columns as a switch were not built: trainer cheap, engine not. What was built, because it was cheap: fewer of the relations' columns (`--xray-cols`).

## The arm

`both-s1`: recipe, data, steps and seed of `ctl-s1` (val-g13 0.018185) plus `--xray --pawn-pairs near --pair-cols 64`. The same seed has `pairs-s1` (0.018050, -0.74%) and `xray-s1` (0.018123, -0.34%).

**Card:** about 3.7 hours: control 145 minutes, pairs 171, triples 189, so some 215 minutes, and about 10 for the checks. A full-size net would take about a quarter longer with both than with pawn pairs alone.

**Start**, on the desktop, in `~/agent-runs/pairs-xray`:

    DRY=1 bash run.sh both-s1     # needs no card; passes
    ~/agent-runs/gpu-search/turn.sh pairs-xray now bash run.sh both-s1 > run.out 2>&1

The run checks the sums of its inputs, 25 GB free and the control, then `check.sh` on the card: switches off, byte for byte the trainer that made the control; forward and backward against the host; the
fast and the plain kernels, and forced catch-ups, give the same bytes; the new rows get weights, and columns that pairs do not feed stay empty; the exported net in this engine (AVX-512 and AVX2) against the
trainer, 2,000 positions; the CPU trainer against the card, for pairs and triples each by themselves. Only then it trains. The net for the engine is `run/both-s1/joined.bin` (`make EVALFILE=`).

`check.sh` deletes each net as soon as it is not needed, `net-*.e1.bin` included.

## Bars (fixed before any training)

@BARS@

## Checked so far

- Engine: updates and walks through real moves equal the definitions, with each kind of rows and together, in builds for both widths of the triples: NEON, AVX-512 (Zen 5) and the AVX2 path. Three fixtures.
- Trainer: gradients against finite differences and batch against reference, triples and pairs together, on all and on fewer columns.
- Engine against trainer, 2,000 positions: mean 0.25 cp, most 0.50, with random rows for both, for triples on 64 columns, and with the facts of files as a third; and with a net that the CPU trainer trained for 24 steps with the
  arm's switches, on AVX-512 and AVX2 (`CPUONLY=1 bash check.sh ...`).
- main's net: bench 134095 as main; perfttest 8 of 8; selftest 100. Rows of zeros: 134095. Random rows: the same count embedded and through `EvalFile`.
- **Not run on a card:** the CUDA trainer is built, and its kernels changed in two places since they last ran there (`--pair-cols`, `--xray-cols`: columns that get no gradient). `check.sh` is the first run.

## Doubts

@DOUBTS@
