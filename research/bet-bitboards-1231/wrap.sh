#!/bin/bash
# wrap.sh UNTIL COMMAND... : stops the games worker, runs the command until the hour UNTIL (epoch seconds), always starts the worker again
U=$1; shift; trap 'sudo systemctl start ob-worker; echo "$(date -u) worker started again" >> ~/bb/wrap.log' EXIT; trap 'kill $C 2>/dev/null; exit 1' TERM INT HUP
echo "$(date -u) $(systemctl is-active ob-worker) before; stop" >> ~/bb/wrap.log; sudo systemctl stop ob-worker
timeout $((U - $(date +%s))) "$@" & C=$!; wait $C
