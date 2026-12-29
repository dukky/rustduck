#!/bin/bash
# arms.sh conc seedbase first last "arms": chunks of 20 games per arm, resumable; on the Mac only on mains power
cd "$(dirname "$0")"; CONC=$1; SB=$2; mkdir -p g
FC=${FC:-./fastchess}; BK=${BK:-uho.epd}; BIN=${BIN:-./rd}
ok() { [ "$(uname)" != Darwin ] || pmset -g batt | grep -q "AC Power"; }
opt() { case $1 in
 a) echo option.AidOn=1 option.AidTac=1000;; a2) echo option.AidOn=1 option.AidTac=515;; b) echo option.AidOn=1 option.AidQuiet=1000;;
 c) echo option.AidOn=1 option.AidTac=1000 option.AidSwap=1;; plant) echo nodes=15000;; same) ;;
 f) echo option.AidOn=1 option.AidTac=1000 option.AidQs=1 option.AidBlend=20;; g) echo option.AidOn=1 option.AidQuiet=1000 option.AidQs=1 option.AidBlend=20;; esac; }
for i in $(seq $3 $4); do for arm in $5; do
  s=$((SB+i)); o=g/$arm-$s; [ -f $o.ok ] && continue
  while :; do
    until ok; do sleep 60; done
    rm -f $o.pgn
    N="nodes=10000"; X=$(opt $arm); case "$X" in nodes=*) NA=$X; X="";; *) NA=$N;; esac
    nice -n 10 $FC -engine cmd=$BIN name=cand $NA $X -engine cmd=$BIN name=main $N -each proto=uci tc=inf option.Hash=32 option.Threads=1 -rounds 10 -repeat -games 2 -concurrency $CONC \
      -openings file=$BK format=epd order=random -srand $s -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -recover -pgnout file=$o.pgn > $o.log 2>&1 &
    p=$!; bad=0
    while kill -0 $p 2>/dev/null; do sleep 5; if ! ok; then bad=1; kill -INT $p; sleep 3; kill $p 2>/dev/null; pkill -x "$(basename $BIN)"; fi; done
    [ $bad = 0 ] && [ $(grep -c '^\[Result "[01]' $o.pgn) -ge 20 ] && break; sleep 20
  done
  touch $o.ok
done; done; echo ARMSDONE $5
