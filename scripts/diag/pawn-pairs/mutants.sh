#!/bin/bash
# mutants.sh WORKDIR, from the repository root of a clean checkout: faults planted in the table of pawn structures (src/rel/pairs.rs), one at a time; agree_files.py must fail on each
F=src/rel/pairs.rs; cp $F "$1/pairs.rs.kept"; trap 'cp "$1/pairs.rs.kept" $F' EXIT
one() { cp "$W/pairs.rs.kept" $F; python3 - "$F" "$2" "$3" <<'P' || { echo "$1: NOT PLANTED"; return; }
import sys
p, a, b = sys.argv[1:]; s = open(p).read(); assert s.count(a) >= 1, a; open(p, 'w').write(s.replace(a, b, 1))
P
  o=$(python3 scripts/diag/pawn-pairs/agree_files.py "$W" --only both --n 30000 2>&1); r=$?
  echo "$1: $([ $r = 0 ] && echo 'NOT SEEN' || echo seen) | $(echo "$o" | grep -E '^both' || echo "$o" | tail -2 | tr '\n' ' ' | cut -c1-200)"; }
W=$1
one "unused entries look like no pawns" "[if FACTS { 255 } else { 0 }; 2]" "[0; 2]"
one "a start that is being replaced is still used" "*i = GONE;" ""
one "a start with the kings on other halves" "&& old.flips == key.flips" ""
one "no pawns at all counted as having the rows already" "let was = if none { 0 } else { was[w] };" "let was = was[w];"
one "the king's half left out of the key" "if self.keys[at] != key {" "if self.keys[at].pawns != key.pawns {"
one "facts seen from one side only" "pawn_row(side, flips[side] != 0, w, i)" "pawn_row(0, flips[side] != 0, w, i)"
one "facts never taken back" "for (of, mut x) in [(0, was & !is[w]), (1, is[w] & !was)]" "for (of, mut x) in [(0, 0), (1, is[w] & !was)]"
