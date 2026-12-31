#!/bin/bash
# The small server, 10,000 nodes, the same openings for every arm: the first batch not yet played of the lowest round, from arms.txt ("arm rounds"), read anew each time. Takes the place of run1.sh, run1b.sh, run3.sh and run4.sh.
cd ~/netgap
while [ ! -e STOP5 ]; do
  n=$(for r in 1 2 3 4 5 6 7 8; do s=$(((r - 1) * 100 + 1)); while read -r a m; do [ $r -le $m ] && [ ! -s "games/$a@10000-$s.done" ] && echo "$a $s"; done < arms.txt; done | awk -v t="$(cat tried.txt 2>/dev/null)" 'index(t, $0 ";") == 0' | head -1)
  [ -n "$n" ] || break
  set -- $n; echo "$n;" >> tried.txt; bash game.sh $1 10000 100 $2
done
