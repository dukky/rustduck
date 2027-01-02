#!/bin/bash
set -eu
mkdir -p tmp/parts/live
git archive 8c8e957d net Cargo.toml Cargo.lock | tar -x -C tmp/parts/live
for width in 32 16; do
    git archive 8c8e957d src | tar -x -C tmp/parts/live
    python3 research/cached-experts/live.py "$width"
    cargo build --release -j1 --offline --manifest-path tmp/parts/live/Cargo.toml >tmp/parts/build$width.log 2>&1
    tmp/parts/live/target/release/rustduck <tmp/parts/roots.txt >tmp/parts/search$width.log 2>tmp/parts/rounds$width
done
