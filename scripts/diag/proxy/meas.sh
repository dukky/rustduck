#!/bin/bash
# agent-job script: builds candidate and base of this shard's patches, then measures them, 4 processes per runner.
# FIRST/COUNT pick the patches (indexes in patches.json); file job.env in this folder sets them.
D=$PWD/scripts/diag/proxy; . ${ENVF:-$D/job.env}; ROOT=$PWD; mkdir -p out bin build; T0=$SECONDS
export RUSTFLAGS="-C target-cpu=native"; lscpu | grep "Model name"
python3 - "$SHARD" "$SHARDS" "$FIRST" "$COUNT" > list.txt <<'P'
import json, sys
s, n, f, c = map(int, sys.argv[1:])
for k, p in enumerate(json.load(open('scripts/diag/proxy/patches.json'))[f:f + c]):
    if k % n == s: print(p['i'], p['sha'], p['base'])
P
b() { # one commit, one core
  [ -d build/$1 ] && return; git init -q build/$1; cd build/$1
  git fetch -q --depth 1 ${REPO:-https://github.com/dukky/rustduck} $1 && git checkout -q FETCH_HEAD && CARGO_BUILD_JOBS=2 cargo build --release > log 2>&1 || { echo "BUILD FAILED $1"; tail -5 log; exit 0; }
  cp "$(ls target/release/rustduck target/release/rustfish 2>/dev/null | head -1)" $ROOT/bin/$1; cd $ROOT; rm -rf build/$1/target; }
export -f b; export ROOT
awk '{print $2; print $3}' list.txt | sort -u | xargs -P ${JOBS:-4} -I{} bash -c 'b {}'
echo "builds done at $((SECONDS - T0)) s"; ls bin | wc -l
A=(); while read i c b; do [ -x bin/$c ] && [ -x bin/$b ] && A+=("$i:$ROOT/bin/$c:$ROOT/bin/$b") || echo "skip patch $i"; done < list.txt
LEFT=$((${LIMIT:-3300} - (SECONDS - T0))); pids=()
for p in ${PARTS:-0 1 2 3}; do taskset -c $((p + ${CPU0:-0})) python3 $D/meas.py ${SEQS:-$D/seqs.jsonl} $p ${NODES:-100000} $LEFT ${HASH:-32} out/m-$SHARD-$p.jsonl.gz "${A[@]}" & pids+=($!); done
for p in "${pids[@]}"; do wait "$p"; done; ls -la out
