#!/bin/bash
# GitHub agent job: search positions from roots.gz, this shard's part, 4 processes.
set -eu
RUSTFLAGS="-C target-cpu=native" cargo build --release 2>&1 | tail -1
B=$PWD/target/release/rustduck; N=$((SHARDS * 4)); gunzip -c scripts/diag/pos/roots.gz | head -n "${LIMIT:-999999}" > roots.txt
for k in 0 1 2 3; do
  i=$((SHARD * 4 + k)); awk "NR % $N == $i" roots.txt > r.$i
  (printf 'poslabel search r.%s 5000 200000 1500 1000\nquit\n' $i | timeout 50m "$B" 2> p.$i > log.$i || true; gzip -9 < p.$i > out/search.$i.gz; grep poslabel log.$i > out/log.$i || true) &
done
wait; cat out/log.*; ls -la out
