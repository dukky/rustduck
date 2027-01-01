#!/bin/bash
# match.sh NAME ROUNDS SRAND "option.ExMode=4 ..." [NODES] [CORES] [NODES MAIN]: arm against main, 25,000 counted nodes a move, pairs of games.
cd ~/excluded
nice -n 10 ~/fastchess -engine cmd=./eng2 name=$1 $4 nodes=${5:-25000} -engine cmd=./eng2 name=main nodes=${7:-25000} \
 -each proto=uci option.Hash=${HASH:-32} -rounds $2 -games 2 -repeat -concurrency ${6:-1} -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -srand $3 \
 -resign movecount=3 score=400 -draw movenumber=40 movecount=8 score=10 -ratinginterval 50 -pgnout file=pgn/$1.pgn > match-$1.txt 2>&1
