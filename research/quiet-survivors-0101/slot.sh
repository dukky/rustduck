#!/bin/bash
# slot.sh cmd... : stops the test worker for one measured job and always starts it again
trap 'sudo systemctl start ob-worker' EXIT; trap "exit 1" INT TERM HUP
sudo systemctl stop ob-worker; echo "start $(date -u +%F' '%T)" >> slots.txt; "$@"; echo "end   $(date -u +%F' '%T)" >> slots.txt
