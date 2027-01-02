#!/bin/bash
# run.sh: on the server, in ~/tabletree: waits until no trainer has run for three minutes (at most 12 hours), stops the OpenBench worker once, trains five nets of 100 million,
# and tiles16x10 if lines12x10 leads the base and all controls; the worker is started again however this ends. T = threads. Log: run.log
cd ~/tabletree || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
say "waiting"; free=0; n=0
while [ $free -lt 18 ]; do
  sleep 10; n=$((n+1)); [ $n -gt 4320 ] && { say "FAILED: a trainer still runs after 12 hours"; exit 1; }
  if pgrep -x nnue-trainer > /dev/null || pgrep -f "^bash \./long.sh" > /dev/null; then free=0; else free=$((free+1)); fi
done
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
train() { say "$*"; setsid python3 arms.py "$@" >> arms.log 2>&1 9>&- & P=$!; wait $P; r=$?; P=; say "ended $r"; [ $r = 0 ] || say "FAILED"; }
train 1 100 base lines12x10 lanes64x3 twins12x10 flat32x10
if python3 leads.py "$(cat REV)-train3" >> run.log 2>&1; then train 1 100 tiles16x10; else say "lines12 does not lead all: no tiles16"; fi
say ALL DONE
