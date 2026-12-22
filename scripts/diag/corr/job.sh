#!/bin/bash
# Agent job: paired fixed-node continuations and node counts for the correctness fixes (see job.py).
set -e
cargo build --release 2>&1 | tail -1
python3 -c 'import chess' 2>/dev/null || python3 -m pip install -q --user --break-system-packages chess
pids=()
for i in 0 1 2 3; do
  python3 scripts/diag/corr/job.py target/release/rustduck "out/r$((SHARD * 4 + i)).jsonl" $((SHARD * 4 + i)) $((SHARDS * 4)) "${BUDGET:-2700}" & pids+=($!)
done
for p in "${pids[@]}"; do wait "$p"; done
wc -l out/*.jsonl
