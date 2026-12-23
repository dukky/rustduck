#!/bin/bash
# Refreshes and instructions per node of the layouts against kb16m-s4 (main's). Exact counts, no times. Needs valgrind.
# usage: run.sh <work folder>. The embedded net with one block copied into all 64 gives every layout the same tree.
cd "$(dirname "$0")/../../.."; W=$1; mkdir -p "$W"
cp net/nnue.bin "$W/ship.bin"
export CARGO_TARGET_DIR=$W/tgt RUSTFLAGS="-C target-cpu=x86-64-v3"
for l in KB16M_S4 KB64_A KB16M_Q4 KB64_L5; do
  sed -i -E "s/^(pub\(crate\) const KING_LAYOUT: KingLayout = )LAYOUT_[A-Z0-9_]+;/\1LAYOUT_$l;/" src/nnue.rs
  for k in 17 50; do
    python3 scripts/diag/kb64a/rep.py "$W/ship.bin" net/nnue.bin $k
    for d in "" 1; do
      if [ -n "$d" ]; then export DIAG=1; else unset DIAG; fi
      cargo build --release 2>&1 | grep -E "^error|Finished"; cp "$W/tgt/release/rustduck" "$W/$l-$k$d"
    done
  done
done
git checkout -q src/nnue.rs net/nnue.bin
for k in 17 50; do for d in 10 13 16 18; do for l in KB16M_S4 KB64_A KB16M_Q4 KB64_L5; do
  echo "refresh net$k d$d $l $(printf 'bench %s\nquit\n' $d | "$W/$l-${k}1" | grep -E 'DIAG|nps' | tr '\n' ' ')"; done; done; done
vg() { printf 'bench %s\nquit\n' "$2" | valgrind --tool=cachegrind --cache-sim=yes --LL=16777216,16,64 --cachegrind-out-file=/dev/null "$1" 2>&1 | grep -E " nps|I  *refs|LL misses|D1  *misses" | sed -E 's/==[0-9]+== *//' | tr -s ' \n' ' '; }
for k in 17 50; do for d in 1 9 13; do for l in KB16M_S4 KB64_A KB16M_Q4 KB64_L5; do echo "valgrind net$k d$d $l $(vg "$W/$l-$k" $d)"; done; done; done
echo RUNDONE
