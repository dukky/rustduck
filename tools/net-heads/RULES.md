# Cheaper final layers: rules, written 23 Dec before any training

**Arms** (control's recipe, data and seeds, only the layer shape changed; `heads.py`):
`h16` (first small layer 16 wide, not 32), seeds 1 and 2, against `ctl-s1` and `ctl-s2`;
`skip` (no linear output beside the small layers, one of the 32 neurons goes straight to the output), seed 1, against `ctl-s1`.
Each shape gets its own warm start, made like the control's (`block2.sh`: 122 sources, 10 + 1 epochs of 400M, seed 1).
First, 6 minutes: epoch 1 of the control's own warm start again; it must give the losses of 6 Dec (same digits expected, more than 0.0003 off stops the night).

**Speed.** `head-cost.sh time` in a quiet window (net evaluations replayed from a tape, so all builds search one tree).
Valid if |dup| + its interval is at most 1.5% on both paths. r = the mean of the AVX-512 and AVX2 log changes in cycles per node.

**Games decide, not loss.** 4,000 games per net on OpenBench, Hash 256, UHO_Lichess_4852_v1: control N=100000,
arm N=100000 x exp(-r). No early stop, no look at the loss first. Before that `head_check.py` must pass on the trained net
(engine against trainer, mean under 0.5 cp).

| | go on | closed | otherwise |
|---|---|---|---|
| `h16`, both seeds pooled | >= +4 | <= 0 | 4,000 more games per seed, then > +2 or closed |
| `skip`, seed 1 | >= +5: train seed 2 | <= 0 | 4,000 more games, then > +3: seed 2, or closed |

"Go on" means a proposal for a full-size run, which the owner decides.

**Engine for the games:** main's code with constants of `src/nnue_head.rs` changed (`H1 = 16`, or `SKIP = true`); control = the same commit unchanged.
Both take their net from `EVALFILE`. H1 = 16 on NEON has not been run on a Mac yet.
