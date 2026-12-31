#!/bin/bash
# waitrun.sh WAITED_FOR SCRIPT MAXSECONDS: start window.sh once no process matches WAITED_FOR and the match worker has been active for ten minutes, or already is
cd ~/clus; n=0
while [ $n -lt 10 ]; do if ! pgrep -f "$1" > /dev/null && [ "$(systemctl is-active ob-worker)" = active ]; then n=$((n + 1)); else n=0; fi; sleep 60; done
exec bash window.sh $2 $3
