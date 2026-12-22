#!/bin/bash
# For agent-job.yml: confirmed-reply samples (fork_probe.py --events 1), 4 processes per runner, time-limited.
set -euo pipefail
SHARD=${SHARD:-0} MIN=${MIN:-46} PROCS=${PROCS:-4}
book=UHO_Lichess_4852_v1.epd
if [ ! -f "$book" ]; then
  curl -fsSL --retry 3 -o "$book.zip" "https://github.com/official-stockfish/books/raw/master/$book.zip"
  python3 -m zipfile -e "$book.zip" .
fi
RUSTFLAGS="-C target-cpu=native" cargo build --release --features forkprobe
mkdir -p out
pids=()
for k in $(seq 0 $((PROCS - 1))); do
  n=$((SHARD * PROCS + k))
  python3 scripts/diag/fork_probe.py --engine "$PWD/target/release/rustduck" --out "$PWD/out/j$n" --book "$book" \
    --first $((2000 + n * 1000)) --count 1000 --events 1 --rate 20000 --control 1000 --minutes "$MIN" &
  pids+=($!)
done
for p in "${pids[@]}"; do wait "$p"; done
rm -f out/*.tmp
wc -l out/*.roots
gzip out/*.rows
