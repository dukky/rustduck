#!/bin/bash
set -euo pipefail
mkdir -p tmp/parts/live
git archive 8c8e957d src net Cargo.toml Cargo.lock | tar -x -C tmp/parts/live
python3 research/cached-experts/live.py 16 stable
python3 research/pawn-query/live.py
python3 research/pawn-query/bridge.py
cargo build --release -j1 --offline --manifest-path tmp/parts/live/Cargo.toml >tmp/parts/lookup.log 2>&1
tmp/parts/live/target/release/rustduck <tmp/parts/roots.txt >tmp/parts/bridge.log 2>tmp/parts/rounds-bridge
