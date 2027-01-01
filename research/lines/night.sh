#!/bin/bash
# night.sh, inside wrap.sh: runs the lines of ~/lines/jobs.txt one after the other; waits up to an hour for a new one; ends at a line STOP or at the time END (seconds since 1970)
cd ~/lines; i=1; idle=0
while [ $(date +%s) -lt $END ]; do
  l=$(sed -n "${i}p" jobs.txt)
  if [ -z "$l" ]; then sleep 10; idle=$((idle + 1)); [ $idle -ge 360 ] && break; continue; fi
  idle=0; [ "$l" = STOP ] && break
  echo "$(date -u +%T) START $l" >> jobs.log; timeout $(( END - $(date +%s) )) bash -c "$l" >> jobs.log 2>&1; echo "$(date -u +%T) DONE $? $l" >> jobs.log; i=$((i + 1))
done
echo "$(date -u +%T) OVER" >> jobs.log
