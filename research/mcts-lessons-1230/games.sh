#!/bin/bash
# games.sh NAME GAMES START "options of the changed side (option.X=Y ...)": 25,000 nodes a move against the same binary with everything off
cd ~/ml; export RUSTDUCK_NET2=$PWD/K186.bin RUSTDUCK_NET3=$PWD/prev.bin; mkdir -p games
[ -s games/$1.ok ] && exit 0; rm -f games/$1.pgn
~/fastchess -engine name=$1 cmd=./bin/rd $4 -engine name=base cmd=./bin/rd -each proto=uci tc=inf nodes=25000 option.Hash=16 option.Threads=1 \
 -openings file=$HOME/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd format=epd order=random start=$3 -srand 1230 -rounds $(($2/2)) -games 2 -repeat -concurrency 4 -recover \
 -ratinginterval 200 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file=games/$1.pgn append=false > games/$1.log 2>&1
grep -E "^Elo|^Games|^Ptnml" games/$1.log | tail -3 | tee games/$1.ok
