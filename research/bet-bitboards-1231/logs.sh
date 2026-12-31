#!/bin/bash
# logs.sh GAMES PREFIX FROM TO STEP NODES : logged searches in blocks, each block once its games are written
cd ~/bb
for ((a = $3; a < $4; a += $5)); do
  while [ "$(tail -1 dg.log | sed -n 's/^datagen: games \([0-9]*\)\/.*/\1/p')0" -lt $((a + $5 + 200))0 ] && ! grep -q '^datagen done' dg.log; do sleep 20; done
  [ -e "log/$2$a.done" ] && continue
  [ -e "log/$2$a.bin" ] && { echo "log/$2$a.bin exists, not finished: skipped"; continue; }
  python3 cmds.py "$1" "log/$2$a.bin" $a $5 $6 | nice -n 19 ./rdlog | tail -1 && touch "log/$2$a.done"
done
