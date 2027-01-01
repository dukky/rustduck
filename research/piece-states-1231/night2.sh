#!/bin/bash
# commit-check: ceiling test of learned piece states, one card night approved by the owner, preparation only
# night2.sh [now]: with "now" straight away (turn.sh waits for the card); without, after a NEW last line PAIRS_END of the second pawn-pair net: the card test (about 3 minutes), then the piece-state night if the test says so. Started by the coordinator:
#   cd ~/agent-runs/piece-states; nohup setsid bash src/research/piece-states-1231/night2.sh > night2.out 2>&1 < /dev/null &
G=~/agent-runs/gpu-search/turn.sh; cd ~/agent-runs/piece-states || exit 1; X=~/agent-runs/pawn-pairs/run.log; S=src/research/piece-states-1231
n0=$(grep -c "PAIRS_END$" $X); : "${n0:=0}"
[ "$1" = now ] || until [ "$(grep -c "PAIRS_END$" $X)" -gt "$n0" ]; do sleep 20; done
$G piece-memory now env CARDTEST=1 bash $S/run.sh > cardtest.out 2>&1
if tail -1 cardtest.log | grep -q "CARDTEST_OK$"; then
  echo "$(date -u +%FT%TZ) card test passed" >> run.log; bash $S/arm.sh > arm.out 2>&1
else echo "$(date -u +%FT%TZ) FAILED: card test: $(tail -1 cardtest.log | cut -c1-200); $(tail -1 cardtest.out | cut -c1-200)" >> run.log; echo "$(date -u +%FT%TZ) PIECE_END" >> run.log; fi
