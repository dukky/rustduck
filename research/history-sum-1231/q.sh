#!/bin/bash
# q.sh: bar 3, move quality at 25,000 nodes; the worker is started again whatever happens
cd ~/histsum; V=$HOME/valceil/ve/bin/python
systemctl is-active -q ob-worker || { echo "server taken" >> wrap.log; exit 1; }
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker started again (quality)" >> wrap.log; }
trap back EXIT; trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) quality: start" >> wrap.log
for a in 0 1 2 3; do timeout 5400 nice -n 5 $V quality.py $a 4 q joint3:j,3,200,0,s:-512 shuffled:s,2,200,0,s:-256 sum:o,2,100,0,s:0 own2s:o,2,200,0,s:0 & done; wait
$V qread.py q joint3 shuffled sum own2s > quality.result; echo "$(date -u +%FT%TZ) Q_END" >> wrap.log
