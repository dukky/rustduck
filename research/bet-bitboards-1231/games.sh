#!/bin/bash
# games.sh NAME NODES ROUNDS START CONC "Opt=val Opt=val" : ./rdg with these options against ./rdg without any, both colours
cd ~/bb; mkdir -p games; o=games/$1@$2-$4; [ -e "$o.done" ] && exit 0
opt=(); for x in $6; do opt+=("option.$x"); done
nice -n ${NICE:-0} ./fastchess -engine name=arm cmd=./rdg "${opt[@]}" -engine name=main cmd=./rdg -each proto=uci tc=inf nodes=$2 option.Hash=32 option.Threads=1 \
 -openings file=UHO.epd format=epd order=random start=$4 -srand 1231 -rounds $3 -games 2 -repeat -concurrency $5 -recover -ratinginterval 0 \
 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file="$o.pgn" append=false > "$o.log" 2>&1 && touch "$o.done"
