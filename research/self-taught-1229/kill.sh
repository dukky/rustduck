#!/bin/bash
# kill.sh WORKERS "CHUNKS" [MODE]: the killing test on one server. A chunk is 10 openings, 20 games, per arm; every chunk plays P and R,
# every fifth also the plant (chunk % 5 = 0) and every tenth the stranger control S (chunk % 10 = 0). WORKERS run at once, 2 games each.
# The lock is a file made by bash itself: mkdir here let two workers through at once.
# A finished chunk has an .ok file, so a stopped run goes on where it was. Fixed nodes: the same chunk gives the same games on any machine.
cd "$(dirname "$0")" || exit 1; W=$1; CH=$2; OUT=${OUT:-g}; mkdir -p $OUT; rm -rf $OUT/lock; mkdir -p $OUT/lock
BIN=${BIN:-./rd}; T=$(cat threshold.txt); R=$(cat random.txt); A="option.AidOn=1"
opt() { case $1 in P) echo $A option.AidPick=1 option.AidThreshold=$T;; R) echo $A option.AidPick=2 option.AidRandom=$R;;
  S) echo $A option.AidPick=1 option.AidThreshold=$T option.AidSwap=1;; plant) ;; *) exit 9;; esac; }
jobs() { for c in $CH; do echo "P $c"; echo "R $c"; [ $((c % 5)) = 0 ] && echo "plant $c"; [ $((c % 10)) = 0 ] && echo "S $c"; done; }
work() { jobs | while read -r a c; do
  o=$OUT/$a-$c; [ -f $o.ok ] && continue; ( set -C; : > $OUT/lock/$a-$c ) 2>/dev/null || continue
  for try in 1 2 3; do
    rm -f $o.pgn $o.cnt; n=10000; [ $a = plant ] && n=15000
    RUSTDUCK_AIDLOG=$PWD/$o.cnt nice -n 5 ./fastchess -engine cmd=$BIN name=cand nodes=$n $(opt $a) -engine cmd=$BIN name=main nodes=10000 -each proto=uci tc=inf option.Hash=32 option.Threads=1 \
      -rounds 10 -repeat -games 2 -concurrency 2 -openings file=openings.epd format=epd order=sequential start=$((c * 10 + 1)) -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 \
      -config outname=$o.json -pgnout file=$o.pgn > $o.log 2>&1 < /dev/null
    [ "$(grep -c '^\[Result "[01]' $o.pgn)" = 20 ] && ! grep -qiE "disconnect|illegal|stall|crash" $o.log && touch $o.ok && break; sleep 5
  done; [ -f $o.ok ] || echo "FAILED $a $c"
done; }
for w in $(seq $W); do work & sleep 1; done; wait; echo "KILLDONE $(ls $OUT/*.ok | wc -l) $(date -u +%H:%M)"
