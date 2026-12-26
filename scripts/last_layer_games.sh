#!/bin/bash
# One server's share of the games of a last-layer tune or match (docs/last-layer-tune.md):  last_layer_games.sh DIR CPUS NAME KEY=VALUE...
# DIR/NAME.log gets the pairs (from= to=), DIR/NAME.txt the messages; DIR/NAME.done appears when every pair is there. Killed or rebooted: the same command goes on.
# Builds and checks the program first, once a DIR. Any failure says FAILED in NAME.txt and ends with code 1.
export PATH=$HOME/.cargo/bin:$PATH
cd "$(dirname "$0")/.."; [ $# -ge 4 ] || { echo "last_layer_games.sh DIR CPUS NAME KEY=VALUE..."; exit 2; }
mkdir -p "$1"; D=$(cd "$1" && pwd); CPUS=$2; NAME=$3; shift 3
say() { echo "$(date -u +%FT%TZ) $*" | tee -a "$D/$NAME.txt"; }; fail() { say "FAILED: $*"; exit 1; }
exec 9> "$D/games.lock"; flock -n 9 || fail "another run holds $D"
[ -e "$D/$NAME.done" ] && { say "done already"; exit 0; }
T=$(taskset -c "$CPUS" nproc) || fail "cpus $CPUS"; RUN="nice -n 10 taskset -c $CPUS"
export CARGO_TARGET_DIR=$D/target RUSTFLAGS="-C target-cpu=native"
want=$(cat src/*.rs Cargo.toml net/nnue.bin | sha256sum | cut -c1-16)
if [ "$(cat "$D/built" 2>/dev/null)" != "$want" ]; then
  command -v cargo > /dev/null || fail "no cargo"
  $RUN cargo test --release --offline -j "$T" --features lastlayer lastgames > "$D/build.out" 2>&1 && grep -q "4 passed; 0 failed" "$D/build.out" || fail "tests, see build.out"
  $RUN cargo build --release --offline -j "$T" --features lastlayer >> "$D/build.out" 2>&1 || fail "build, see build.out"
  cp "$D/target/release/rustduck" "$D/lastgames.new" && mv "$D/lastgames.new" "$D/lastgames" || fail "copy"
  b=$($RUN "$D/lastgames" bench 2>&1 | tail -1); [[ "$b" == "146525 nodes"* ]] || fail "bench: $b"
  echo "$want" > "$D/built"; say "built, $b"
fi
from=0; for w in "$@"; do case $w in from=*) from=${w#*=} ;; to=*) to=${w#*=} ;; esac; done; [ -n "$to" ] || fail "to= is missing"
say "start on cpus $CPUS: $*"
out=$(echo "lastgames $* log=$D/$NAME.log threads=$T" | $RUN "$D/lastgames" 2>&1 | grep -v "^id\|^option"); say "$(echo $out)"
have=$(grep "^P .* \.$" "$D/$NAME.log" | awk -v a="$from" -v b="$to" '$2 >= a && $2 < b && !s[$2]++ {n++} END {print n + 0}')
[ "$have" = $((to - from)) ] || fail "$have of $((to - from)) pairs"
touch "$D/$NAME.done"; say "ALL $have PAIRS THERE"
