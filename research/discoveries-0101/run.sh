#!/bin/bash
# run.sh GAMES_PER_PART: two parts, one core each: self-play with the 100k searches, then the arms on them.
cd ~/disc || exit 1
for p in 0 1; do
  ( echo "disc games 20270101 $((p * $1)) $((p * $1 + $1)) 3000 100000 g$p.txt" | nice -n 10 ./rd > g$p.log 2>&1
    echo "disc arms g$p.txt a$p.txt 0 1 80 20" | nice -n 10 ./rd > a$p.log 2>&1
    echo done > a$p.done ) &
done
wait
