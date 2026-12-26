#!/bin/bash
# trainers for the net-input arms from the bundle; 2 jobs, no GPU
set -euo pipefail
A=$HOME/agent-runs/net-inputs; cd $A
export PATH=$HOME/cuda-12.8/bin:$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$A/tgt CARGO_BUILD_JOBS=2
[ -d src ] || git clone -q --shared ~/dev/rustduck src
cd src; git fetch -q https://github.com/dukky/rustduck.git net-data-1226 main; git fetch -q ../wt.bundle HEAD; git checkout -q FETCH_HEAD; git log -1 --oneline
nice -n 19 cargo test --release --features h1-32 --manifest-path tools/nnue-trainer/Cargo.toml -- --test-threads 2 2>&1 | grep -E "^test result|FAILED|panicked|^error" || true
for t in nnue-trainer nnue-trainer-cuda; do nice -n 19 cargo build --release --features h1-32 --manifest-path tools/$t/Cargo.toml 2>&1 | grep -E "error|warning: k|Finished" ; done
mkdir -p ../bin; cp $CARGO_TARGET_DIR/release/nnue-trainer $CARGO_TARGET_DIR/release/nnue-trainer-cuda ../bin/
sha256sum ../bin/*; echo BUILD_OK
