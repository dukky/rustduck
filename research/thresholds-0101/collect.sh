#!/bin/bash
# collect.sh ID: on the Mac, one thread: games whose asked positions are labelled, in files of 60 games, seeds 2710000+100*ID+n. Starts a file only on mains power and with 26 GB free; ends when STOP exists.
cd "$(dirname "$0")/../../../thr-data" || exit 1; mkdir -p col
for n in $(seq 0 99); do
  [ -f STOP ] && exit; f=col/c$1-$n; [ -f $f.bin ] && continue
  until pmset -g batt | grep -q "AC Power" && [ $(df -g / | awk 'END{print $4}') -ge 26 ] && [ $(pgrep -x eng-thr | wc -l) -lt ${MAX:-2} ]; do [ -f STOP ] && exit; sleep 60; done
  echo "datagen $f.txt 60 25000 1 $((2710000 + 100 * $1 + n))" | RUSTDUCK_THR=$f.part,60,1000 nice -n 15 ./eng-thr > /dev/null 2>&1 && mv $f.part $f.bin; rm -f $f.txt
done
