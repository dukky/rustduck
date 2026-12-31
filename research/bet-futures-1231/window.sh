#!/bin/bash
# window.sh HOURS: stops the OpenBench worker, holds the server until RELEASE exists or the hours are over, always starts the worker again
cd ~/futures; [ -e RELEASE ] && unlink RELEASE
back() { touch STOP; sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker started again" >> window.log; }
trap back EXIT; trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) worker stopped" >> window.log; [ -e STOP ] && unlink STOP
for i in $(seq $(($1 * 360))); do [ -e RELEASE ] && break; sleep 10; done
