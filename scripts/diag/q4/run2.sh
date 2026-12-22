#!/bin/bash
# commit-check: value: refresh counts of the proposed combined tables on one tree; ~5 min laptop; desktop closed
set -eu
D=~/rustduck-data/q4-games/diag; L=~/agent-runs/lap.sh
for x in KB16M_S4 KB16M_Q4 KB64_L5 XA XB; do sed -i '' -E "s/^(pub\(crate\) const KING_LAYOUT: KingLayout = )LAYOUT_[A-Z0-9_]+;/\1LAYOUT_$x;/" src/nnue.rs
 env -u CARGO_TARGET_DIR $L make EXE=$D/x EVALFILE=$HOME/rustduck-data/l5-games/ctl-s1.bin >$D/x.log 2>&1 || { tail -20 $D/x.log; exit 1; }
 echo "== $x"; printf "setoption name EvalFile value $D/one.bin\nbench 16\nquit\n" | $L /usr/bin/time -l $D/x 2>&1 | grep -E "EvalFile|DIAG|nps|instructions"; done
echo RUNDONE
