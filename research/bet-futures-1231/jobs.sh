#!/bin/bash
# jobs.sh OUT JOB...: nets.py on the learning set L and main set M, four at a time, a job each
cd ~/futures; o=$1; shift; mkdir -p $o
printf '%s\n' "$@" | xargs -P 4 -I{} sh -c "ve/bin/python nets.py L M $o {} >> $o/log 2>&1 || echo {} FAILED >> $o/log"
