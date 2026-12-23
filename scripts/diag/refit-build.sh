#!/bin/bash
# Agent job: builds and tests the refit tool and the extractor (AVX2), results in out/.
# Ends well whatever happens: build errors are in out/log.txt.
export RUSTFLAGS="-C target-cpu=haswell"
T=tools/nnue-trainer/Cargo.toml
{
  cargo test --release --features h1-32 --manifest-path $T refit
  cargo build --release --features h1-32 --manifest-path $T && cp tools/nnue-trainer/target/release/nnue-trainer out/refit-tool
  cargo build --release && cp target/release/rustduck out/rustduck-extract
} > out/log.txt 2>&1
exit 0
