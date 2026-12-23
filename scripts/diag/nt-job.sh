#!/bin/bash
# Agent job (agent-job.yml): ntagree.py on 4 processes a shard. PLAN = scripts/diag/nt-plan.json, SECS = search time.
set -euo pipefail
SECS=${SECS:-2900}; PLAN=${PLAN:-scripts/diag/nt-plan.json}; PROCS=${PROCS:-4}; BASE=${BASE:-51000}
RUSTFLAGS="-C target-cpu=native" cargo build --release --quiet
mkdir -p out; B=target/release/rustduck; [ -n "${CARGO_TARGET_DIR:-}" ] && B=$CARGO_TARGET_DIR/release/rustduck
printf 'bench\nquit\n' | $B | tail -1 | tee out/bench.txt; grep -q '^132228 ' out/bench.txt
pids=()
for p in $(seq 0 $((PROCS - 1))); do
  python3 scripts/diag/ntagree.py $B "out/a-$SHARD-$p.jsonl" $((BASE + SHARD * 10 + p)) "$SECS" "$PLAN" & pids+=($!)
done
for p in "${pids[@]}"; do wait "$p"; done
rm -f out/*.dg; wc -l out/*.jsonl
