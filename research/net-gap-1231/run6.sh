#!/bin/bash
# The large server: like run5.sh with the nodes in the list, queue.txt: "arm nodes rounds". Ends at 01:30 UTC whatever is left.
cd ~/netgap; export FC=./fastchess Q=1
while [ ! -e STOP6 ] && [ "$(date -u +%H%M)" -gt 1900 -o "$(date -u +%H%M)" -lt 0115 ]; do
  n=$(for r in 1 2 3 4 5 6; do s=$(((r - 1) * 100 + 1)); while read -r a k m; do [ $r -le $m ] && [ ! -s "games/$a@$k-$s.done" ] && echo "$a $k $s"; done < queue.txt; done | awk -v t="$(cat tried6.txt 2>/dev/null)" 'index(t, $0 ";") == 0' | head -1)
  [ -n "$n" ] || break
  set -- $n; echo "$n;" >> tried6.txt; bash game.sh $1 $2 100 $3
done
