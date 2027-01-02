#!/bin/bash
# run.sh: on the server, in ~/tabletree, when the server is free: the OpenBench worker off, the short nets, the choice of rates, the long ones; the worker is started again
# however this ends. STOP=1: ends after the short ones. Log: run.log. Ends nothing that it did not start: if another trainer runs, it stops.
cd ~/tabletree || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
pgrep -x nnue-trainer > /dev/null && { say "FAILED: another trainer runs"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 2
train() { say "$*"; setsid python3 arms.py "$@" >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; }
short="base"; for x in x3 x10 ""; do for a in tiles16 lines12 flat32 lanes64 rand16 twins12; do short="$short $a$x"; done; done
train 1 12 $short
L=$(python3 choose.py "$(cat REV)-train3" 2>> run.log) || { say "FAILED: choose"; exit 1; }
say "chosen: $L"; [ -n "$STOP" ] && exit 0
train 1 100 old:base $L
say ALL DONE
