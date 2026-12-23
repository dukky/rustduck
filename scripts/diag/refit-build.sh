#!/bin/bash
# Agent job: builds and tests the refit tool and the extractor (AVX2), results in out/.
set -eu
export RUSTFLAGS="-C target-cpu=haswell"
T=tools/nnue-trainer/Cargo.toml
cargo test --release --features h1-32 --manifest-path $T refit 2>&1 | tail -15
cargo build --release --features h1-32 --manifest-path $T
cargo build --release
cp tools/nnue-trainer/target/release/nnue-trainer out/refit-tool
cp target/release/rustduck out/rustduck-extract
