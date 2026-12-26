#!/bin/bash
# Known-answer check of the last-layer tune (docs/last-layer-tune.md, rules fixed there): the net's last layer is damaged by a known amount; does the tune repair it?
#   last_layer_known.sh DIR THREADS [CPUS]     DIR has starts.fen, dirs.txt; CPUS as for taskset. From the top of a checkout. Goes on where it stopped. No verdict drawn.
set -e -o pipefail
D=$(cd "$1" && pwd); T=$2; RUN="nice -n 10 ${3:+taskset -c $3}"; NODES=${NODES:-5000} SIZE=${SIZE:-10} C=${C:-7} MATCH=${MATCH:-4000} PAIRS=${PAIRS:-3000} ROUNDS=${ROUNDS:-4}; export CARGO_TARGET_DIR=$D/target
S="python3 scripts/last_layer_tune.py"; say() { echo "$(date -u +%FT%TZ) $*" | tee -a "$D/known.txt"; }
native=; [ "$(uname -m)" = x86_64 ] && native="-C target-cpu=native"
export RUSTFLAGS="$native"
if [ ! -e "$D/checked" ]; then
  $RUN cargo test --release --offline -j "$T" --features lastlayer lastgames 2>&1 | grep "test result" | head -1 | tee -a "$D/known.txt" | grep -q "4 passed; 0 failed"
  $RUN cargo build --release --offline -j "$T"; say "bench of the normal build: $($RUN "$D/target/release/rustduck" bench 2>&1 | tail -1)"
  $RUN cargo build --release --offline -j "$T" --features lastlayer; cp "$D/target/release/rustduck" "$D/lastgames"
  b=$($RUN "$D/lastgames" bench 2>&1 | tail -1); say "bench with the feature: $b"; [[ "$b" == "146525 nodes"* ]]; touch "$D/checked"
fi
play() { say "$1: $(echo "lastgames $2 starts=$D/starts.fen log=$D/$1.log nodes=$NODES threads=$T" | $RUN "$D/lastgames" | tr '\n' ' ')"; }
elo() { grep "Z $1: " "$D/known.txt" | tail -1 | sed -n 's/.*Elo \([-+0-9.]*\) (95% \([-+0-9.]*\) to \([-+0-9.]*\)).*/\1 \2 \3/p'; }
if [ ! -e "$D/tune.json" ]; then
  python3 scripts/net_last_layer.py read net/nnue.bin "$D/net.layer"
  $S damage "$D/dirs.txt" "$D/net.layer" "$D/damaged.layer" "$SIZE" 99 4 > "$D/truth.txt"
  play loss "mode=match A=$D/damaged.layer B=net from=0 to=$MATCH"
  read -r loss _ high <<< "$(elo loss)"
  awk -v h="$high" 'BEGIN {exit !(h < -15)}' || { say "GATE: the loss is not clearly above 15: no tune, no verdict"; exit 0; }
  h=$(awk -v l="$loss" -v s="$SIZE" 'BEGIN {printf "%.5f", -l / (32 * s * s)}')
  $S start "$D/tune.json" dirs="$D/dirs.txt" base="$D/damaged.layer" use=4 c=$C h="$h" prior=10 pairs=$PAIRS seed=1227
fi
for ((r = 0; r < ROUNDS; r++)); do
  [ -e "$D/round$r.done" ] && continue
  w=$($S layer "$D/tune.json" "$D/centre$r.layer"); w=${w#*: }
  play "round$r" "$w skip=10000"
  $S round "$D/tune.json" "$D/round$r.log" > "$D/round$r.txt"; touch "$D/round$r.done"; say "round $r taken in"
done
$S layer "$D/tune.json" "$D/tuned.layer" > /dev/null
play back "mode=match A=$D/tuned.layer B=$D/damaged.layer from=0 to=$MATCH skip=4000"
play rest "mode=match A=$D/tuned.layer B=net from=0 to=$MATCH skip=22000"
say "loss $(elo loss); won back $(elo back); against the undamaged net $(elo rest)"
