#!/bin/bash
set -eu
d=tmp/ens
mkdir -p "$d/engine"
git archive a21c76ed Cargo.toml Cargo.lock src net | tar -x -C "$d/engine"
cat research/ensemble-0102/extract.rs >>"$d/engine/src/nnue.rs"
cat research/ensemble-0102/expose.rs >>"$d/engine/src/nnue_head.rs"
cd "$d"
ln -sf "${DATA:-$HOME/rustduck-data}/val-current.bin" g19.bin
ln -sf "${DATA:-$HOME/rustduck-data}/kb64a-mix/val-t80-mar.bin" march.bin
cd engine
CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=8 cargo test --offline --release -j1 ensemble_extract -- --nocapture
