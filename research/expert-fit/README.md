# Standalone pawn and minor experts · 2 January

Question before results. Do the two representations help a small Rustduck trained jointly, beyond ordinary piece lanes, and does the cross term help beyond adding the two contexts? Independent of lookup-train-0102. This branch is a CPU trainer experiment based on table-tree-0101 (20eacc54). No engine integration or games.

## Matched screen

All four arms start from scratch, two seeds each, reversed order for seed 2. 256 hidden units, kb8m, factorised and mirrored, 8 pairwise-skip heads, 128 attack columns, 906 near pawn pairs across **all** remaining columns, no file or other auxiliaries. Learning rate 0.001 to 0.00001 by cosine over 512 steps with batches of 16,384, lambda 0.5, WDL skip 4. Same order and mirror stream within seed. All weights including the accumulator and head train jointly.

* base is the shared recipe alone.
* lanes adds the established 16 gated plain piece lanes per view, head only. 28,704 additional floats.
* pm-add and pm-cross have 29,856 additional floats each. Both use 24,576 embedding weights like lanes, a 16-value output per view and the same 4,096-weight projection shape into the first head layer. The extra 1,152 floats are the encoder projections and extra biases. Both start identically. Per perspective, the two encoders sum their own 64-wide piece rows with biases, use 32 clipped gated units and project independently to 16 clipped outputs P and M. Add returns (P + M)/√2. Cross adds P times M elementwise. Additive refers to this merge, the shared downstream head remains nonlinear.

Training recomputes each vector since weights move. At inference cache P and M separately by the two colours' relevant bitboards in that perspective's reflected coordinates. The king's file half affects reflection. This differs from the previous fixed-orientation timing prototype and requires new engine timing. The readout takes both vectors and the live piece IDs, so a future lookup readout can use the same encoders. The training sidecar stores floats and must be loaded with the correct arm flags.

## Decision

One short screen, 8,388,608 retained positions per net from six packed Rustduck 5k-node self-play shards. Score fresh reloads on V (current g19) and H (524,288 shuffled positions from a separate self-play shard R3003). Primary comparison is cross versus lanes and add, profiling scale independently as in the earlier lanes study. Check raw scale too. Require improvement on both pools against both controls on average with both seeds agreeing before prioritising a larger comparison. Check base in case all arms regress. A short screen cannot close the direction. In particular early learning speed may dominate. Paired intervals across blocks of 8,192 positions describe position sampling only, conditional on the scales and two seeds.

Run from this branch root with the archived local shards specified in run.py and hold.py. The trainer uses its caller as loader and zero extra decoder threads, so the pool including its caller uses two CPU threads.

```sh
cargo build --release --offline -j1 --manifest-path tools/nnue-trainer/Cargo.toml
bash research/expert-fit/study.sh
```
