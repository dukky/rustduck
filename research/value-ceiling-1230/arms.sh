#!/bin/bash
# arms.sh FIRST LAST: rounds of 100 games through all arms, 5,000 nodes a move, each round on the same openings; `J` games at once. Stops when STOP exists.
cd ~/valceil; mkdir -p g; J=${J:-3}
A="full:AidOn=1 net:AidBlend=7 q:AidRfp=0 r:AidQs=0 false:AidSide=1 missed:AidSide=2 score:AidSide=3 under:AidSide=4 near:AidNear=50 far:AidFar=50 quiet:AidKind=1 tact:AidKind=2"
for r in $(seq $1 $2); do s=$((1+50*(r-1))); L="$A"; [ $r = 1 ] && L="$A swap:AidSwap=1"
  for a in $L; do n=${a%%:*}; o=${a#*:}; [ -f STOP ] && exit; [ -f g/$n-$s.ok ] && continue
    ./fc-val -engine name=$n cmd=./eng2 option.AidOn=1 option.AidNodes=100 option.$o -engine name=base cmd=./eng2 -each proto=uci tc=inf nodes=5000 option.Hash=16 option.Threads=1 \
     -openings file=$HOME/netgain/UHO.epd format=epd order=random start=$s -srand 1230 -rounds 50 -games 2 -repeat -concurrency $J -recover -ratinginterval 0 \
     -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file=g/$n-$s.pgn append=false > g/$n-$s.log 2>&1 && touch g/$n-$s.ok
    echo $(date +%H:%M) $n $s $(grep -E "^Elo" g/$n-$s.log | tail -1); done; done
