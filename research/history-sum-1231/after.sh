#!/bin/bash
# after.sh: the control that was missing (today's rule with the same doubled step), after the main run; explains, decides nothing
cd ~/histsum; V=$HOME/valceil/ve/bin/python
until grep -q ' end ' wrap.log; do sleep 5; done; sleep 10
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker started again (after)" >> wrap.log; }
trap back EXIT; trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) after: start" >> wrap.log
A=(o,2,100,0,t o,2,200,0,t o,2,200,0,s o,2,300,0,s s,2,200,0,s j,2,200,0,s j,2,300,0,s j,3,200,0,s o,3,200,0,s)
for a in 0 1 2 3; do timeout 5000 nice -n 5 $V shadow.py tune.txt $a 4 100 after ${A[*]} & done; wait
$V read.py after today,own/2/today,own/2,own/3,shuffled/2,joint/2,joint/3,joint3/2,own3/2 > after.result
for a in 0 1 2 3; do timeout 5000 nice -n 5 $V ntd.py $a 4 ntd2 main own2t:o,2,200,0,t:0 own2s:o,2,200,0,s:0 & done; wait
$V ntdread.py ntd2 > ntd2.result; echo "$(date -u +%FT%TZ) AFTER_END" >> wrap.log
