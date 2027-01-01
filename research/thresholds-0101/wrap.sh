#!/bin/bash
# wrap.sh CMD...: runs CMD with the OpenBench worker stopped, which is started again however this ends. Starts only if the worker is active (nobody else has the machine).
cd ~/thr0101 || exit 1; exec 9> wrap.lock; flock -n 9 || { echo "already running"; exit 1; }
[ "$(systemctl is-active ob-worker)" = active ] || { echo "$(date -u +%FT%TZ) worker not active: the machine is in use" >> wrap.log; exit 1; }
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker $(systemctl is-active ob-worker)" >> wrap.log; }
trap back EXIT; trap 'kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
echo "$(date -u +%FT%TZ) stop, run: $*" >> wrap.log; sudo systemctl stop ob-worker
setsid "$@" & P=$!; wait $P; echo "$(date -u +%FT%TZ) ended $?" >> wrap.log
