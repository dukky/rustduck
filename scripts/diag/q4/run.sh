#!/bin/bash
# commit-check: value: refreshes and instructions per node of q4 vs s4; ~5 min laptop; desktop closed
set -eu
Q=~/rustduck-data/q4-games; D=$Q/diag; L=~/agent-runs/lap.sh; C=~/rustduck-data/l5-games/ctl-s1.bin
cd /private/tmp/claude-501/s/808620566713/scratchpad/run22/q4-diag
for p in s4:S4 q4:Q4; do sed -i '' -E "s/^(pub\(crate\) const KING_LAYOUT: KingLayout = )LAYOUT_[A-Z0-9_]+;/\1LAYOUT_KB16M_${p#*:};/" src/nnue.rs
 env -u CARGO_TARGET_DIR $L make EXE=$D/diag-${p%:*} EVALFILE=$C >/dev/null 2>&1; done
b() { echo "== $1 $(basename $2) d$3"; printf "setoption name EvalFile value $2\nbench $3\nquit\n" | $L /usr/bin/time -l $1 2>&1 | grep -E "EvalFile|DIAG|nps|instructions"; }
for d in 16 1; do for n in $D/rep.bin; do b $D/diag-s4 $n $d; b $D/diag-q4 $n $d; b $Q/ctl-new.engine $n $d; b $Q/q4-s1.engine $n $d; done; done
b $D/diag-s4 $C 16; b $D/diag-q4 $Q/q4-s1.bin 16; b $Q/ctl-new.engine $C 16; b $Q/q4-s1.engine $Q/q4-s1.bin 16
echo RUNDONE
