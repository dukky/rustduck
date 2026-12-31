#!/bin/bash
# commit-check: ceiling test of learned piece states, one card night approved by the owner, preparation only
# arm.sh ["LOGFILE LAST-LINE-PATTERN"]   starts the piece-state night. With the argument it first waits until the last line of that log matches (extended pattern), well or badly ended: nothing of
# the job before it is needed. Without, it takes its turn at once: turn.sh waits for the card. HRS=6 gives it 6 hours in place of 8. Started by the coordinator, e.g.
#   cd ~/agent-runs/piece-states; nohup setsid bash src/research/piece-states-1231/arm.sh "$HOME/agent-runs/JOB/run.log JOB_END$|NOT STARTED" > arm.out 2>&1 < /dev/null &
cd ~/agent-runs/piece-states || exit 1
end() { echo "$(date -u +%FT%TZ) $*" >> run.log; echo "$(date -u +%FT%TZ) PIECE_END" >> run.log; exit 1; }
if [ -n "$1" ]; then
  read -r log pat <<< "$1"; [ -n "$pat" ] && [ -d "$(dirname "$log")" ] || end "NOT STARTED: arm.sh wants 'LOGFILE PATTERN', got '$1'"
  until [ -s "$log" ] && tail -1 "$log" | grep -qE -- "$pat"; do sleep 30; done
fi
ends() { grep -c "PIECE_END$" run.log 2>/dev/null; }; before=$(ends)
~/agent-runs/gpu-search/turn.sh piece-states now bash src/research/piece-states-1231/run.sh "${HRS:-8}" > run.out 2>&1
[ "$(ends)" != "$before" ] || end "ended without its last line: $(tail -1 run.out | cut -c1-200)"
