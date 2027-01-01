#!/bin/bash
# queue.sh HOURS, inside wrap.sh: runs the lines of jobs.txt one after the other; ends at a line STOP, after 40 minutes without a new line, or HOURS after its start
cd ~/netpairs; end=$(( $(date +%s) + $1 * 3600 )); i=1; idle=0; P=
trap 'kill $P 2>/dev/null; exit 130' INT TERM HUP
while [ $(date +%s) -lt $end ]; do
  l=$(sed -n "${i}p" jobs.txt)
  if [ -z "$l" ]; then sleep 10; idle=$((idle + 1)); [ $idle -ge 240 ] && break; continue; fi
  idle=0; [ "$l" = STOP ] && break
  echo "$(date -u +%T) START $l" >> jobs.log; timeout $(( end - $(date +%s) )) bash -c "$l" >> jobs.log 2>&1 & P=$!; wait $P; echo "$(date -u +%T) DONE $? $l" >> jobs.log; i=$((i + 1))
done
echo "$(date -u +%T) OVER" >> jobs.log
