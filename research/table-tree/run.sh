#!/bin/bash
# run.sh: on the server, in ~/tabletree: waits until no trainer and none of the others' scripts (net pairs, memory) has run for three minutes (at most 12 hours), stops the OpenBench worker once, trains the nets named in ARMS
# at 100 million; the worker is started again however this ends. T = threads. (First screen: `base lines12x10 lanes64x3 twins12x10 flat32x10`, then `leads.py`.) Log: run.log
cd ~/tabletree || exit 1
exec 9> run.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }
say "waiting"; free=0; n=0
while [ $free -lt 18 ]; do
  sleep 10; n=$((n+1)); [ $n -gt 4320 ] && { say "FAILED: a trainer still runs after 12 hours"; exit 1; }
  if pgrep -x nnue-trainer > /dev/null || pgrep -f "^(/bin/)?bash (.*/)?(go|wrap|queue|long|mem2)\.sh" > /dev/null; then free=0; else free=$((free+1)); fi
done
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap '[ -n "$P" ] && kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 3
train() { say "$*"; setsid python3 arms.py "$@" >> arms.log 2>&1 9>&- & P=$!; wait $P; r=$?; P=; say "ended $r"; [ $r = 0 ] || say "FAILED"; }
train 1 100 ${ARMS:?}
# Arms that need a review first: only if the file REVIEWED is there by then (waits for it up to an hour, with the worker on again).
if [ -n "$LATER" ]; then
  if [ ! -f REVIEWED ]; then back; for i in $(seq 1 360); do [ -f REVIEWED ] && break; sleep 10; done; sudo systemctl stop ob-worker; sleep 3; fi
  if [ -f REVIEWED ]; then train 1 100 $LATER; else say "FAILED: no review, left out: $LATER"; fi
fi
say ALL DONE
