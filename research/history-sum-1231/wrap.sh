#!/bin/bash
# wrap.sh: takes the reserved server once the study before us has given it back (worker active again), runs run.sh for at most 5 hours, starts the worker again whatever happens
cd ~/histsum
n=0; while [ $n -lt 4 ]; do
  if systemctl is-active -q ob-worker && ! pgrep -f '/run[.]sh' > /dev/null; then n=$((n+1)); else n=0; fi; sleep 20; done
back() { sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker started again" >> wrap.log; }
trap back EXIT; trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) start" >> wrap.log
timeout 17400 ./run.sh >> run.out 2>&1; echo "$(date -u +%FT%TZ) end $?" >> wrap.log
