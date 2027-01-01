#!/bin/bash
# night.sh, inside wrap.sh: runs the lines of jobs.txt one after the other; waits up to 40 minutes for a new one, ends at a line STOP or 14 hours after its start
cd ~/cheap; end=$(( $(date +%s) + 14 * 3600 )); i=1; idle=0
while [ $(date +%s) -lt $end ]; do
  l=$(sed -n "${i}p" jobs.txt)
  if [ -z "$l" ]; then sleep 10; idle=$((idle + 1)); [ $idle -ge 240 ] && break; continue; fi
  idle=0; [ "$l" = STOP ] && break
  echo "$(date -u +%T) START $l" >> jobs.log; timeout $(( end - $(date +%s) )) bash -c "$l" >> jobs.log 2>&1; echo "$(date -u +%T) DONE $? $l" >> jobs.log; i=$((i + 1))
done
echo "$(date -u +%T) OVER" >> jobs.log
