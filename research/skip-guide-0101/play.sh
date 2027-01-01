#!/bin/bash
# play.sh NAME ENGINE ROUNDS SEED NODES "opts" [CONC] ["opts of the other side"] : ENGINE with opts against itself with the guide off, fixed nodes, pairs of openings
cd ~/skipguide0101; mkdir -p g; A=(); for o in $6; do A+=("option.$o"); done; B=(); for o in $8; do B+=("option.$o"); done
[ -s g/$1.pgn ] && { echo "$1 exists"; exit 0; }
nice -10 ~/fastchess -engine cmd=./$2 name=cand nodes=$5 "${A[@]}" -engine cmd=./$2 name=main nodes=$5 "${B[@]}" -each proto=uci tc=inf option.Hash=32 option.Threads=1 -rounds $3 -repeat -games 2 -concurrency ${7:-2} \
 -openings file=$HOME/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd format=epd order=random -srand $4 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -recover -ratinginterval 1000 -pgnout file=g/$1.pgn > g/$1.log 2>&1
echo "$1 $2 $5 [$6] v [$8] $(grep -A3 '^Results of cand' g/$1.log | tail -3 | tr '\n' ' ')" | tee -a results.txt
