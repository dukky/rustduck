#!/bin/bash
# Research job (agent-job.yml): nodes per depth and root moves for each arm. 4 processes per shard.
set -euo pipefail
S=${SHARD:-0}; N=${SHARDS:-1}; SECS=${SECS:-2700}; P=4
RUSTFLAGS="-C target-cpu=native" cargo build --release --features tune 2>&1 | tail -1
mkdir -p out
pids=()
for p in $(seq 0 $((P-1))); do
  python3 scripts/diag/growth/arms.py out/s$S-p$p.jsonl $((S*P+p)) $((N*P)) "$SECS" "${LIM:-depth 17}" & pids+=($!)
done
for x in "${pids[@]}"; do wait "$x"; done
wc -l out/*.jsonl
