#!/bin/bash
# on the server, in ~/ml: rd.tgz (this branch), mc.tgz (Monte Carlo engine), nets beside them
set -e; cd ~/ml; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
mkdir -p rd mc; tar xzf rd.tgz -C rd; tar xzf mc.tgz -C mc
cp nnue.bin rel.bin mc/experiments/chesscore-nnue/net/
(cd rd; cargo build --release -q --features tune 2>&1 | grep -A9 ^error || true; cp target/release/rustduck ../bin/rd)
(cd mc/experiments/gumbel-search; cargo build --release -q 2>&1 | grep -A9 ^error || true; cp target/release/mcts_uci ~/ml/bin/mcts)
printf 'bench\nquit\n' | ./bin/rd | tail -1; echo built
