#!/bin/bash
# Refreshes and instructions per node of kb64-a against kb16m-s4 (main's layout), on a shared server: exact counts, no times.
# usage: run.sh <s4 net> <kb64-a net> <work folder>; valgrind on PATH.
set -eu
cd "$(dirname "$0")/../../.."; S4=$1 A=$2 W=$3; mkdir -p "$W"; SLOT=${SLOT:-$HOME/agents/slot.sh}
python3 scripts/diag/kb64a/rep.py "$S4" "$W/rep.bin"
export CARGO_TARGET_DIR=$W/tgt RUSTFLAGS="-C target-cpu=x86-64-v3"
for l in KB16M_S4 KB64_A KB16M_Q4 KB64_L5; do
  sed -i -E "s/^(pub\(crate\) const KING_LAYOUT: KingLayout = )LAYOUT_[A-Z0-9_]+;/\1LAYOUT_$l;/" src/nnue.rs
  for d in "" 1; do
    if [ -n "$d" ]; then export DIAG=1; else unset DIAG; fi
    [ -s "$W/$l$d" ] || { $SLOT cargo build --release 2>&1 | tail -1; cp "$W/tgt/release/rustduck" "$W/$l$d"; }
  done
done
git checkout -q src/nnue.rs
go() { printf 'setoption name EvalFile value %s\nbench %s\nquit\n' "$2" "$3"; }
for l in KB16M_S4 KB64_A KB16M_Q4 KB64_L5; do for d in 10 13 16; do echo "== refresh $l same-tree d$d"; go x "$W/rep.bin" $d | $SLOT "$W/${l}1" | grep -E "DIAG|nps"; done; done
for p in "KB16M_S4 $S4" "KB64_A $A"; do set -- $p; for d in 13 16; do echo "== refresh $1 own net d$d"; go x "$2" $d | $SLOT "$W/${1}1" | grep -E "DIAG|nps"; done; done
vg() { go x "$2" "$3" > "$W/in"; $SLOT valgrind --tool=cachegrind --cache-sim=yes --LL=16777216,16,64 --cachegrind-out-file=/dev/null "$1" < "$W/in" 2>&1 | grep -E " nps|I  *refs|LL refs|LL misses|D1  *misses"; }
for d in 1 10 13; do for l in KB16M_S4 KB64_A; do echo "== instructions $l same-tree d$d"; vg "$W/$l" "$W/rep.bin" $d; done; done
for d in 1 13; do echo "== instructions KB16M_S4 own net d$d"; vg "$W/KB16M_S4" "$S4" $d; echo "== instructions KB64_A own net d$d"; vg "$W/KB64_A" "$A" $d; done
echo RUNDONE
