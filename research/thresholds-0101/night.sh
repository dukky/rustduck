#!/bin/bash
# night.sh, inside wrap.sh on the server: trains each arm and seed, then plays. Needs data/tree.real.bin, data/tree.swap.bin, data/ord/*.rfp, ship.bin(.rel), trn, eng, fastchess, UHO.epd. SIZE, W (weight of the ordinary data), LR, MU from night.conf
cd ~/thr0101 || exit 1; . ./night.conf; mkdir -p nets; end=$(( $(date +%s) + 15 * 3600 )); export SCRIPTS=$PWD
train() { # NAME DATA SEED ARGS
  n=$1 d=$2 s=$3; shift 3; [ -f nets/$n.net ] && return
  TH=4 LR=$LR ./tr.sh nets/$n.bin $SIZE $s --data $d --data data/ord --data-weight $W "$@" > nets/$n.log 2>&1 && python3 join.py nets/$n.bin nets/$n.net
  rm -f nets/$n.ckpt nets/$n.e1.bin nets/$n.e1.bin.rel; echo "$(date +%H:%M) trained $n" >> games.log; }
python3 join.py ship.bin nets/ship.net
for s in 1 2; do
  train V$s data/tree.real.bin $s
  train T$s data/tree.real.bin $s --thr real,$MU,50
  train S$s data/tree.swap.bin $s --thr real,$MU,50
done
for r in $(seq 0 9); do for p in "T1 V1" "T1 S1" "T2 V2" "T2 S2" "V1 ship" "T1 ship" "V2 ship" "T2 ship"; do set -- $p
  k=150; [ $2 = ship ] && k=50; o=$((1 + r * k)); case $1 in *2) o=$((o + 100000));; esac
  [ $(date +%s) -lt $end ] && ./match.sh $1 $2 $k $o; done; done
echo "$(date +%H:%M) OVER" >> games.log
