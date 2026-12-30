#!/bin/bash
# arm.sh: starts the 768-wide net once the pair of ~/agent-runs/xray has ended and its control, which is the control here too, is there. Started by the coordinator:
#   cd ~/agent-runs/cheap; nohup setsid bash arm.sh > arm.out 2>&1 < /dev/null &
cd ~/agent-runs/cheap || exit 1; X=~/agent-runs/xray
until [ -s $X/run.log ] && tail -1 $X/run.log | grep -q "XRAY_END$"; do sleep 30; done
[ -s $X/run/ctl-s1/done.txt ] || { echo "$(date -u +%FT%TZ) NOT STARTED: xray has ended without its control" >> run.log; exit 1; }
~/agent-runs/gpu-search/turn.sh cheap now bash run.sh h768-s1 > run.out 2>&1
