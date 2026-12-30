#!/bin/bash
# match.sh NAME USES ROUNDS START [more options for the arm]: arm against the all-old engine (6294d947 itself: the build with all uses old was shown to be the same), 100k nodes a move, 2 games a line.
cd ~/netgain; n=$1; u=$2; r=$3; s=$4; shift 4; mkdir -p games
~/fastchess -engine name=$n cmd=${ARMCMD:-./two-bin} $([ $u = - ] || echo option.Uses=$u) "$@" -engine name=old cmd=${OLDCMD:-./old-bin} \
 -each proto=uci tc=inf nodes=100000 option.Hash=16 option.Threads=1 \
 -openings file=UHO.epd format=epd order=random start=$s -srand 1229 -rounds $r -games 2 -repeat -concurrency 4 \
 -recover -ratinginterval 0 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file=games/$n-$s.pgn append=false > games/$n-$s.log 2>&1
grep -E "^(Elo|Games|Ptnml)" games/$n-$s.log | tail -3 | sed "s/^/$n $u /"
