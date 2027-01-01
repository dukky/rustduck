#!/bin/bash
# night.sh JOBS UNTIL, inside wrap.sh: the lines of JOBS one after the other; lines may be added while it runs; a line STOP or 20 minutes without one ends it. Nothing runs past UNTIL (UTC, as `date -d` reads it)
cd ~/wings; end=$(date -u -d "$2" +%s); i=1; idle=0
while [ $(( $(date +%s) + 1500 )) -lt $end ]; do
  l=$(sed -n "${i}p" "$1")
  if [ -z "$l" ]; then sleep 10; idle=$((idle + 1)); [ $idle -ge 120 ] && break; continue; fi
  idle=0; [ "$l" = STOP ] && break
  echo "$(date -u +%T) START $l" >> jobs.log; timeout $(( end - $(date +%s) )) bash -c "$l" >> jobs.log 2>&1; echo "$(date -u +%T) DONE $? $l" >> jobs.log; i=$((i + 1))
done
echo "$(date -u +%T) OVER" >> jobs.log
