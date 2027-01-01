#!/bin/bash
# wrap.sh CMD...: runs CMD with the OpenBench worker stopped, which is started again however this ends. Refuses unless the worker is active now. Log: ~/wings/wrap.log
cd ~/wings || exit 1
exec 9> wrap.lock; flock -n 9 || { echo "already running"; exit 1; }
[ "$(systemctl is-active ob-worker)" = active ] || { echo "worker not active: somebody else has the machine"; exit 1; }
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker $(systemctl is-active ob-worker)" >> wrap.log; }
trap back EXIT; trap 'kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
echo "$(date -u +%FT%TZ) stop, run: $*" >> wrap.log
sudo systemctl stop ob-worker
setsid "$@" & P=$!; wait $P; echo "$(date -u +%FT%TZ) ended $?" >> wrap.log
