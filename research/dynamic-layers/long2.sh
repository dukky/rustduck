#!/bin/bash
# long2.sh: on canada, in ~/dynlayers: d2 at x1 on 400 million positions of train8, beside the finished control (old/base+s8). Worker stopped once, started again however it ends. Log: run.log
cd ~/dynlayers || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
pgrep -x nnue-trainer > /dev/null && { say "FAILED: a trainer runs"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
say "1 400 old:base+s8 d2x1z4+s8"; T=4 DATA=train8 setsid python3 arms.py 1 400 old:base+s8 d2x1z4+s8 >> arms.log 2>&1 9>&- & P=$!; wait $P; say "ended $?"; P=
say ALL DONE
