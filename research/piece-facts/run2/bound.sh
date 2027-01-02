#!/bin/bash
# commit-check: no training: bound.sh NAME JOINED...: the 16-bit bound of trained nets (the engine's own test, which reads the embedded net), and the measuring binaries for AVX2
cd ~/agent-runs/piece-narrow/src || exit 1
export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=$HOME/agent-runs/piece-narrow/tgt RUSTFLAGS="-C target-cpu=haswell"
N="nice -n 19 taskset -c 4-7"
while [ $# -ge 2 ]; do cp "$2" net/nnue.bin; : > net/rel.bin; echo "$1: $($N cargo test --release embedded_sums -- --nocapture 2>&1 | grep -E 'no lane|^error|test result: F' | head -3)"; shift 2; done
git checkout -q -- net
