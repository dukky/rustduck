#!/bin/bash
# agent-job script: judge labels for seqs.jsonl, 4 processes per runner
set -e
mkdir -p out tmpjob
curl -sSfL --retry 3 https://github.com/official-stockfish/Stockfish/releases/download/sf_19/stockfish-linux-x86-64-universal.tar.gz | tar xz -C tmpjob
SF=$PWD/tmpjob/stockfish/stockfish-linux-x86-64-universal
D=scripts/diag/proxy; pids=()
for p in 0 1 2 3; do taskset -c $p python3 $D/label.py $D/seqs.jsonl $((SHARD * 4 + p)) $((SHARDS * 4)) "$SF" ${NODES:-4000000} out/label-$SHARD-$p.jsonl & pids+=($!); done
for p in "${pids[@]}"; do wait "$p"; done
wc -l out/*
