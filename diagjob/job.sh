#!/bin/bash
# Research job for .github/workflows/agent-job.yml: 4 processes per runner, results in out/.
set -e
SECS=${SECS:-2700}; ROOT=$PWD; mkdir -p out tmpjob
export RUSTFLAGS="-C target-cpu=native"
cargo build --release --features tune 2>&1 | tail -1
git clone -q --depth 1 -b v9.1 https://github.com/lucametehau/CloverEngine tmpjob/clover
make -C tmpjob/clover/src build_flag=avx2 EXE=anchor > tmpjob/clover.log 2>&1
mkdir -p tmpjob/sf && curl -sSfL --retry 3 https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-linux-x86-64-universal.tar.gz | tar xz -C tmpjob/sf
SF=$ROOT/tmpjob/sf/stockfish/stockfish-linux-x86-64-universal
pids=()
for p in 0 1 2 3; do
  python3 diagjob/job.py $((SHARD * 4 + p)) "$SECS" out/s$SHARD-$p.jsonl target/release/rustduck tmpjob/clover/src/anchor "$SF" & pids+=($!)
done
for p in "${pids[@]}"; do wait "$p"; done
wc -l out/*.jsonl
