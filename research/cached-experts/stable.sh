#!/bin/bash
set -eu
git archive 8c8e957d src | tar -x -C tmp/parts/live
python3 research/cached-experts/live.py 16 stable
cargo build --release -j1 --offline --manifest-path tmp/parts/live/Cargo.toml >tmp/parts/stable.log 2>&1
tmp/parts/live/target/release/rustduck <tmp/parts/roots.txt >tmp/parts/search-stable.log 2>tmp/parts/rounds-stable
