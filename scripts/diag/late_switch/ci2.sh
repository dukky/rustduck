#!/bin/bash
# agent-job.yml script: 4 workers per shard.
set -e
export RUSTFLAGS="-C target-cpu=native"
cargo build --release 2>&1 | tail -1
E=$PWD/target/release/rustduck
printf 'bench\nquit\n' | $E | tail -1
mkdir -p out
pids=()
for i in 0 1 2 3; do
  python3 scripts/diag/late_switch/drive2.py $E $((SHARD * 4 + i)) $((SHARDS * 4)) out/$SHARD-$i.jsonl ${MINS:-48} $CAP &
  pids+=($!)
done
for p in "${pids[@]}"; do wait $p; done
wc -l out/*.jsonl
