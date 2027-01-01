#!/bin/bash
# wrap.sh CMD...: CMD with the OpenBench worker stopped; the worker is started again however this ends. At most 14 hours. Log wrap.log.
cd ~/disc || exit 1
exec 9> wrap.lock; flock -n 9 || { echo "already running"; exit 1; }
[ "$(systemctl is-active ob-worker)" = active ] || { echo "the worker is not active: somebody else may be timing here"; exit 1; }
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker $(systemctl is-active ob-worker)" >> wrap.log; }
trap back EXIT; trap 'kill $P 2>/dev/null; exit 130' INT TERM HUP
echo "$(date -u +%FT%TZ) stop, run: $*" >> wrap.log
sudo systemctl stop ob-worker
timeout 14h "$@" 9>&- & P=$!; wait $P; echo "$(date -u +%FT%TZ) ended $?" >> wrap.log
