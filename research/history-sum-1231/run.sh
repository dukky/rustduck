#!/bin/bash
# run.sh: tuning, choice, held-out reading, live node counts
cd ~/histsum; V=$HOME/valceil/ve/bin/python
say() { echo "$(date -u +%FT%TZ) $*"; }
all() { for a in 0 1 2 3; do nice -n 5 $V "$1" "${@:2:${K:-0}}" $a 4 "${@:$((${K:-0} + 2))}" & done; wait; }
say start
K=1 all shadow.py tune.txt 100 tune $(cat tune.arms); say tuned
$V choose.py; cat tune.result
K=1 all shadow.py held.txt 100 held $(cat held.arms); say held
$V read.py held "$(cat held.names)" | tee held.result
K=0 all ntd.py ntd main $(cat live.arms); say counted
$V ntdread.py ntd | tee ntd.result
