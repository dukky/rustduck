#!/bin/bash
# run.sh: on madrid, in ~/dynlayers. Ends the factored-pairs run there by TERM to its script (it ends its own children and starts the OpenBench worker), stops the worker,
# trains the short nets, chooses the rates, trains the long ones; the worker is started again however this ends. Log: run.log
cd ~/dynlayers || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
W=$(pgrep -f "^bash take.sh")
if [ -n "$W" ]; then say "TERM to $W"; kill -TERM $W; for i in $(seq 1 60); do pgrep -f "^bash take.sh" > /dev/null || break; sleep 1; done; fi
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap 'kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 2
pgrep -x nnue-trainer > /dev/null && { say "FAILED: a trainer still runs"; exit 1; }
train() { say "$*"; setsid python3 arms.py "$@" >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; }
train 1 12 base d2x3z4 q2x3z4 n2x3 d2x10z4 q2x10z4 n2x10 d2x1z4 q2x1z4 n2x1 d2x3
L=$(python3 choose.py "$(cat REV)-train3" 2>> run.log) || { say "FAILED: choose"; exit 1; }
say "chosen: $L"
train 1 100 old:base $L
say ALL DONE
