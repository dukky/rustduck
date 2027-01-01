#!/bin/bash
# wrap.sh CMD...: runs CMD with the OpenBench worker stopped; it is started again however this ends (KEEP_OFF=1: left as it was found). Log: ~/lines/wrap.log
mkdir -p ~/lines; cd ~/lines || exit 1
exec 9> wrap.lock; flock -n 9 || { echo "already running"; exit 1; }
back() { [ -z "$KEEP_OFF" ] && sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker $(systemctl is-active ob-worker)" >> wrap.log; }
trap back EXIT; trap 'kill $P 2>/dev/null; exit 130' INT TERM HUP
echo "$(date -u +%FT%TZ) stop, run: $*" >> wrap.log
[ -z "$KEEP_OFF" ] && sudo systemctl stop ob-worker
"$@" 9>&- & P=$!; wait $P; echo "$(date -u +%FT%TZ) ended $?" >> wrap.log
