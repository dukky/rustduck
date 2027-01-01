#!/bin/bash
# quiet.sh SCRIPT ARGS: runs it with the worker stopped; the worker always starts again.
trap 'sudo systemctl start ob-worker' EXIT INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
timeout 3h bash "$@"
