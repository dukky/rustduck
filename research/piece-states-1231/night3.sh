#!/bin/bash
# commit-check: ceiling test of learned piece states, one card night approved by the owner, preparation only
# night3.sh: the card test (about 3 minutes) in a turn of its own, then the piece-state night through arm.sh if the test's last line is CARDTEST_OK. Waits for the card (turn.sh), for no other run. Started by the coordinator:
#   cd ~/agent-runs/piece-states; nohup setsid bash src/research/piece-states-1231/night3.sh > night3.out 2>&1 < /dev/null &
G=~/agent-runs/gpu-search/turn.sh; cd ~/agent-runs/piece-states || exit 1; S=src/research/piece-states-1231
$G piece-memory now env CARDTEST=1 bash $S/run.sh > cardtest.out 2>&1
if tail -1 cardtest.log | grep -q "CARDTEST_OK$"; then
  echo "$(date -u +%FT%TZ) card test passed" >> run.log; bash $S/arm.sh > arm.out 2>&1
else echo "$(date -u +%FT%TZ) FAILED: card test: $(tail -1 cardtest.log | cut -c1-200); $(tail -1 cardtest.out | cut -c1-200)" >> run.log; echo "$(date -u +%FT%TZ) PIECE_END" >> run.log; fi
