#!/bin/bash
# long.sh: on nuremberg, in ~/dynlayers: does the gain last? 400 million positions of train8, as the control of the factored-pairs study there (old/base+s8).
# Stops the OpenBench worker once, trains d2 and q2, then n2 if it can end before 07:30 UTC; starts the worker again however it ends. Log: run.log
cd ~/dynlayers || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
pgrep -x nnue-trainer > /dev/null && { say "FAILED: a trainer runs"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
train() { say "$*"; T=8 DATA=train8 setsid python3 arms.py "$@" >> arms.log 2>&1 9>&- & P=$!; wait $P; r=$?; P=; say "ended $r"; }
t0=$(date +%s)
train 1 400 old:base+s8 d2x3z4+s8 q2x3z4+s8
one=$(( ($(date +%s) - t0) * 6 / 10 ))  # seconds a net, with room
if [ $(( $(date +%s) + one )) -lt "$(date -u -d '2027-01-02 07:30' +%s)" ]; then train 1 400 n2x3z4+s8; else say "too late for n2"; fi
say ALL DONE
