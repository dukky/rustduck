#!/bin/bash
# play.sh name rounds seed nodesA "opts A" nodesB "opts B" : the arm (A) against B, 4 games at a time, UHO openings, both colours
cd "$(dirname "$0")"; export RUSTDUCK_LTPRIOR=$PWD/prior.txt
A=(); for o in $5; do A+=("option.$o"); done; B=(); for o in $7; do B+=("option.$o"); done
[ -s g/$1.pgn ] && { echo "$1 exists"; exit 0; }
L=$(( $(date -u -d "${END:-2100-01-01}" +%s) - $(date +%s) )); [ $L -gt 120 ] || { echo "$1 no time"; exit 0; }
mkdir -p g; timeout --foreground $L ./fastchess -engine cmd=./${BIN:-lt} name=cand nodes=$4 "${A[@]}" -engine cmd=./${BIN:-lt} name=main nodes=$6 "${B[@]}" -each proto=uci tc=inf option.Hash=32 option.Threads=1 -rounds $2 -repeat -games 2 -concurrency ${CONC:-4} \
 -openings file=uho.epd format=epd order=random -srand $3 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 -recover -ratinginterval 100 -pgnout file=g/$1.part > g/$1.log 2>&1 ; mv g/$1.part g/$1.pgn
python3 score.py g/$1.pgn | tee -a results.txt
