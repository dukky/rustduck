#!/bin/bash
# games.sh <hours cap> <arm:arm:rounds>...: matches with the worker stopped; the trap always starts it again.
cd ~/betr; mkdir -p g; CAP=$1; shift
trap 'sudo systemctl start ob-worker' EXIT
trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker
END=$(( $(date +%s) + CAP * 3600 ))
B=~/obworker/src/Client/Books/UHO_Lichess_4852_v1.epd
s=${SEED:-1}
for m in "$@"; do
  IFS=: read a b r <<< "$m"; s=$((s+1))
  left=$(( END - $(date +%s) )); [ $left -lt 60 ] && break
  (cd g && timeout $left ../fc -engine cmd=../r/eng2 name=a$a option.ZoneArm=$a -engine cmd=../r/eng2 name=b$b option.ZoneArm=$b \
    -each tc=inf nodes=${NODES:-20000} option.Hash=64 -openings file=$B format=epd order=random -srand $s -repeat -rounds $r -games 2 -concurrency 4 \
    -draw movenumber=40 movecount=8 score=8 -resign movecount=4 score=600 -ratinginterval 100 -pgnout file=$a-$b-$s.pgn min=true > $a-$b-$s.log 2>&1)
done
touch g/done
