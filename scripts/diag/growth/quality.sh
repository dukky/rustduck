#!/bin/bash
# Research job (agent-job.yml): root-move quality of the shallower null retry against main and a random cut.
set -euo pipefail
S=${SHARD:-0}; N=${SHARDS:-1}; SECS=${SECS:-2800}; P=4
T=$(mktemp -d)
curl -sSfL --retry 5 -o "$T/sf.tar.gz" https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-linux-x86-64-universal.tar.gz
tar xzf "$T/sf.tar.gz" -C "$T"
cp "$(find "$T" -name 'stockfish-linux-x86-64-universal' -type f | head -1)" ./sf; chmod +x ./sf; rm -rf "$T"
RUSTFLAGS="-C target-cpu=native" cargo build --release --features tune 2>&1 | tail -1
mkdir -p out
pids=()
for p in $(seq 0 $((P-1))); do
  python3 scripts/diag/growth/quality.py out/q$S-p$p.jsonl $((S*P+p)) $((N*P)) "$SECS" "${LIM:-depth 17}" "${JN:-1000000}" & pids+=($!)
done
for x in "${pids[@]}"; do wait "$x"; done
wc -l out/q*.jsonl
