#!/bin/bash
# night.sh, inside wrap.sh: the lines of jobs.txt one after the other; waits up to 30 minutes for a new one, ends at STOP
cd ~/disc; i=1; idle=0
while :; do
  l=$(sed -n "${i}p" jobs.txt)
  if [ -z "$l" ]; then sleep 10; idle=$((idle + 1)); [ $idle -ge 180 ] && break; continue; fi
  idle=0; [ "$l" = STOP ] && break
  echo "$(date -u +%T) START $l" >> jobs.log; bash -c "$l" >> jobs.log 2>&1; echo "$(date -u +%T) DONE $? $l" >> jobs.log; i=$((i + 1))
done
echo "$(date -u +%T) OVER" >> jobs.log
