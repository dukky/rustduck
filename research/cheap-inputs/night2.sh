#!/bin/bash
# night2.sh JOBS UNTIL, inside wrap.sh: as night.sh, with its own list of jobs and a fixed end (a time that `date -d` reads, UTC); no job starts that could not end before it (40 minutes)
cd ~/cheap; end=$(date -u -d "$2" +%s); i=1; idle=0
while [ $(( $(date +%s) + 2400 )) -lt $end ]; do
  l=$(sed -n "${i}p" "$1")
  if [ -z "$l" ]; then sleep 10; idle=$((idle + 1)); [ $idle -ge 240 ] && break; continue; fi
  idle=0; [ "$l" = STOP ] && break
  echo "$(date -u +%T) START $l" >> jobs.log; timeout $(( end - $(date +%s) )) bash -c "$l" >> jobs.log 2>&1; echo "$(date -u +%T) DONE $? $l" >> jobs.log; i=$((i + 1))
done
echo "$(date -u +%T) OVER $1" >> jobs.log
