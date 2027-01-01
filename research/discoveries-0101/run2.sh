#!/bin/bash
# Second test: fresh roots, arms2 on the selected ones, judges. Two cores.
cd ~/disc || exit 1
while [ ! -f j2.done ]; do sleep 5; done
mkdir -p two; cd two
for p in 0 1; do
  ( echo "disc games 20270102 $((p * 500)) $((p * 500 + 500)) 3000 100000 g$p.txt" | nice -n 10 ../rd2 > g$p.log 2>&1
    echo "disc arms2 g$p.txt a$p.txt 0 1 0 0" | nice -n 10 ../rd2 > a$p.log 2>&1 ) &
done
wait
DISC_DIR=~/disc/two nice -n 10 python3 ../judge.py rise 'A|B|T|zero|[SR]\d?(key|key25|key300|d4|d8|head|label)' > j.log 2>&1
echo done > j.done
