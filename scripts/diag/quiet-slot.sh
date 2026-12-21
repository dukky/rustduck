#!/bin/bash
# quiet-slot.sh <command...>: hold BOTH measurement slots and run pinned to cpu 8, so no other slot run disturbs it.
[ -e "$HOME/agent-runs/speed/QUIET" ] && [ -z "$SPEED_QUIET" ] && { echo "quiet window: wait for QUIET to go away" >&2; exit 75; }
exec 7>"$HOME/agent-runs/speed/slot8.lock"; flock 7
exec 8>"$HOME/agent-runs/speed/slot10.lock"; flock 8
echo "slot cpu8, cpu10 held idle" >&2
exec taskset -c 8 "$@"
