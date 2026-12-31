#!/bin/bash
# off.sh COMMAND...: with this server's OpenBench worker stopped; it starts again however the command ends. At most $MAXH hours.
trap 'sudo systemctl start ob-worker; date -u +"%F %T worker back" >> ~/netgap/off.log' EXIT; trap 'exit 143' TERM INT HUP
sudo systemctl stop ob-worker; date -u +"%F %T worker stopped: $*" >> ~/netgap/off.log
timeout -k 20 $(( ${MAXH:-9} * 3600 )) "$@" & wait $!
