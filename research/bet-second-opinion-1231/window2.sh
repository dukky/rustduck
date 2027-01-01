#!/bin/bash
# window.sh SCRIPT HOURS: the OpenBench worker is stopped while SCRIPT runs and started again whatever happens; a timer starts it after HOURS in any case
cd ~/so
T=so-$$
back() { sudo systemctl stop $T.timer; sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) worker started again" >> window.log; }
trap back EXIT; trap 'exit 1' INT TERM HUP
sudo systemd-run --quiet --unit=$T --on-active=${2}h systemctl start ob-worker
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) worker stopped for $1" >> window.log
timeout ${2}h bash $1 >> ${1%.sh}.log 2>&1
