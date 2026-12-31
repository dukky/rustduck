#!/bin/bash
# window.sh SCRIPT MAXSECONDS: run SCRIPT with the match worker stopped; the worker is started again whatever happens
cd ~/clus; export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
back() { trap '' INT TERM HUP; [ -n "$P" ] && kill -- -$P 2>/dev/null; sudo systemctl start ob-worker; echo "$(date -u +%FT%TZ) end $1 worker $(systemctl is-active ob-worker)" >> window.log; }
trap 'back '$1 EXIT; trap 'exit 1' INT TERM HUP
sudo systemctl stop ob-worker; echo "$(date -u +%FT%TZ) begin $1" >> window.log
setsid timeout $2 bash $1 >> window.out 2>&1 & P=$!
wait $P; echo "$1 rc $?" >> window.log
