#!/bin/bash
# slot.sh <command...>: run one measurement pinned to an exclusive slot (cpu 8 or 10).
# While the file QUIET exists here, only runs with SPEED_QUIET=1 may start (quiet window, reviewer only).
# Waits for a slot. Keep each call under ~10 minutes. Prints the slot used to stderr.
D=$HOME/agent-runs/speed
while :; do
  if [ -e "$D/QUIET" ] && [ -z "$SPEED_QUIET" ]; then sleep 15; continue; fi
  for c in 8 10; do
    exec 9>"$D/slot$c.lock"
    if flock -n 9; then echo "slot cpu$c" >&2; taskset -c $c "$@"; exit $?; fi
    exec 9>&-
  done
  sleep 5
done
