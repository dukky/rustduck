#!/bin/bash
# take.sh WRAPPER_PID MINUTES ARM...: on madrid. Ends the run of another study by TERM to its wrapper (it ends its own children and starts the OpenBench worker),
# once its current net is in its results.tsv (one line more than now), at the latest after MINUTES (0: at once); then trains the arms with the worker stopped,
# which is started again however this ends. Log: ~/factored/take.log
cd ~/factored || exit 1
exec 9> take.lock; flock -n 9 || { echo "already running"; exit 1; }
say() { echo "$(date -u +%FT%TZ) $*" >> take.log; }
W=$1; M=$2; shift 2
if kill -0 "$W" 2>/dev/null; then
  tr '\0' ' ' < /proc/$W/cmdline | grep -q "lines/wrap.sh" || { say "FAILED: $W is not the wrapper"; exit 1; }
  n=$(wc -l < ~/lines/results.tsv); end=$(( $(date +%s) + M * 60 ))
  while [ $(date +%s) -lt $end ] && [ "$(wc -l < ~/lines/results.tsv)" = "$n" ] && kill -0 "$W" 2>/dev/null; do sleep 1; done
  say "TERM to $W, its results: $(wc -l < ~/lines/results.tsv) nets"; kill -TERM "$W"
  for i in $(seq 1 30); do kill -0 "$W" 2>/dev/null || break; sleep 1; done
fi
pgrep -x nnue-trainer > /dev/null && { say "FAILED: a trainer still runs, nothing touched"; exit 1; }
back() { sudo systemctl start ob-worker; say "worker $(systemctl is-active ob-worker)"; }
trap back EXIT; trap 'kill -- -$P 2>/dev/null; exit 130' INT TERM HUP
sudo systemctl stop ob-worker; sleep 2
say "worker $(systemctl is-active ob-worker), arms $*"
setsid python3 arms.py 1 100 "$@" > arms.log 2>&1 9>&- & P=$!; wait $P; say "ENDED $?"
