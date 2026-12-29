#!/bin/bash
# Rounds of 100 games an arm through all arms, from the same place in the book as the all-new match; arms named in double.txt play a second chunk on other lines. Stops after a round when STOP exists.
cd ~/netgain
for r in $(seq 1 40); do
  s=$((1+50*(r-1))); t=$((5001+50*(r-1)))
  for i in 0 1 2 3 4 5; do z=000000; o=111111; a=${z:0:$i}1${z:$((i+1))}; d=${o:0:$i}0${o:$((i+1))}
    [ -f games/alone$i-$s.ok ] || { bash match.sh alone$i $a 50 $s && touch games/alone$i-$s.ok; }
    [ -f games/drop$i-$s.ok ] || { bash match.sh drop$i $d 50 $s && touch games/drop$i-$s.ok; }
    if grep -qx $i double.txt 2>/dev/null; then
      [ -f games/alone$i-$t.ok ] || { bash match.sh alone$i $a 50 $t && touch games/alone$i-$t.ok; }
      [ -f games/drop$i-$t.ok ] || { bash match.sh drop$i $d 50 $t && touch games/drop$i-$t.ok; }
    fi
  done
  [ $r -le 2 ] && { bash match.sh stranger 111111 50 $s option.Stranger=1; bash match.sh allnew 111111 50 $t; }
  [ $r -le 4 ] && { ARMCMD=./seed-bin bash match.sh seed 000000 50 $s; ARMCMD=./jitter-bin bash match.sh jitter 000000 50 $s; }
  echo ROUND $r $(date); [ -f STOP ] && break
done; echo GAMESDONE
