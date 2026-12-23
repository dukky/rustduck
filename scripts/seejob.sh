#!/bin/bash
# Batch sampling of quiet moves for one search question; see seejob.py. Uses SHARD from the workflow.
set -e
export RUSTFLAGS="-C target-cpu=native"; cargo build --release 2>&1 | tail -1
for j in 0 1 2 3; do python3 scripts/seejob.py $((SHARD * 4 + j)) ${GAMES:-200} ${NODES:-300000} out/z$((SHARD * 4 + j)).txt & done
wait; wc -l out/*.txt; test -s out/z$((SHARD * 4)).txt
