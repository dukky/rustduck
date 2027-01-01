#!/bin/bash
# hold.sh MINUTES: keeps the worker off for so long, or until ~/pe/HOLD is removed; then it starts, whatever ends this
trap 'sudo systemctl start ob-worker; rm -f ~/pe/HOLD' EXIT
trap 'exit 1' INT TERM HUP
touch ~/pe/HOLD; sudo systemctl stop ob-worker
end=$((SECONDS + $1 * 60)); while [ -e ~/pe/HOLD ] && [ $SECONDS -lt $end ]; do sleep 5; done
