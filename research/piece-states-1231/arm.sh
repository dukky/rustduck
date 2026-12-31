#!/bin/bash
# commit-check: ceiling test of learned piece states, one card night approved by the owner, preparation only
# arm.sh: starts the piece-state night when the narrower net (~/agent-runs/cheap) has ended, well or badly: nothing of it is needed here. Started by the coordinator:
#   cd ~/agent-runs/piece-states; nohup setsid bash arm.sh > arm.out 2>&1 < /dev/null &
cd ~/agent-runs/piece-states || exit 1; C=~/agent-runs/cheap; X=~/agent-runs/xray
# cheap/arm.sh may also end without a turn, if x-ray left no control
until [ -s $C/run.log ] && tail -1 $C/run.log | grep -qE "CHEAP_END$|NOT STARTED"; do
  # x-ray never started because the full-size run failed: then neither will ever end; the coordinator decides
  [ -s $X/run.log ] && tail -1 $X/run.log | grep -q "NOT STARTED" && { echo "$(date -u +%FT%TZ) NOT STARTED: the jobs before it were not started" >> run.log; exit 1; }
  sleep 30
done
~/agent-runs/gpu-search/turn.sh piece-states now bash src/research/piece-states-1231/run.sh "${1:-8}" > run.out 2>&1
