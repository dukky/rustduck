#!/bin/bash
# timed.sh LOG ab.py-args... : the OpenBench worker stands still only while this runs
cd ~/cheap1230; L=$1; shift
trap 'sudo systemctl start ob-worker; echo "WORKER $(systemctl is-active ob-worker) $(date -u +%T)" >> $L; echo DONE >> $L' EXIT
sudo systemctl stop ob-worker; sleep 3; echo "START $(date -u +%T) load $(cut -d" " -f1 /proc/loadavg)" > $L
python3 ab.py "$@" >> $L 2>&1
