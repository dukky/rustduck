#!/bin/bash
# runarms.sh ARMS NODES CONC BATCH : plays the arms of the file (name|options|rounds) in turn, a batch of openings at a time, until all have their rounds or STOP exists
cd ~/bb
while [ ! -e STOP ]; do
  todo=
  for ((s = 1; s < 100000 && ${#todo} == 0; s += $4)); do
    more=0
    while IFS='|' read -r a o r; do
      [ -z "$a" ] && continue; [ $s -le "$r" ] && more=1
      [ $s -le "$r" ] && [ ! -e "games/$a@$2-$s.done" ] && ! grep -qx "$a@$2-$s" bad.txt 2>/dev/null && { todo="$a|$o|$s"; break; }
    done < "$1"
    [ $more = 0 ] && break
  done
  [ -z "$todo" ] && break
  IFS='|' read -r a o s <<< "$todo"
  ./games.sh "$a" $2 $4 $s $3 "$o"; [ -e "games/$a@$2-$s.done" ] || echo "$a@$2-$s" >> bad.txt
done
