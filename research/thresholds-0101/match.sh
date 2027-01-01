#!/bin/bash
# match.sh A B PAIRS START [NODES]: nets/A against nets/B in the same engine, UHO openings from START on, both colours, 4 games at once; log and PGN in g/
cd ~/thr0101; mkdir -p g; n=$1-$2-$4; [ -f g/$n.ok ] && exit
L="nodes=${5:-25000} tc=inf"; [ "${5:-}" = clock ] && L="tc=10+0.1"
./fastchess -engine name=$1 cmd=./eng option.EvalFile=$PWD/nets/$1.net -engine name=$2 cmd=./eng option.EvalFile=$PWD/nets/$2.net -each proto=uci $L option.Hash=16 option.Threads=1 \
 -openings file=UHO.epd format=epd order=random start=$4 -srand 101 -rounds $3 -games 2 -repeat -concurrency ${J:-4} -recover -ratinginterval 0 \
 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -pgnout file=g/$n.pgn append=false > g/$n.log 2>&1 && touch g/$n.ok
echo "$(date +%H:%M) $n $(grep -E "^Elo" g/$n.log | tail -1)" | tee -a games.log
