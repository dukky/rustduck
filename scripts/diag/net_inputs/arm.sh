#!/bin/bash
# arm.sh: waits for test 2 of the tuner (gamemem) on 27 Dec, then joins the queue for the card behind it and runs both arms in one turn.
# Joins once gamemem has held the card for 90 minutes, or, if that was never seen, at 11:00 UTC. Holds nothing until then.
cd ~/agent-runs/net-inputs || exit 1
G=~/agent-runs/gpu-search
while [ $(date +%s) -lt $(date -u -d "2026-12-27 11:00" +%s) ]; do
  l=$(cat $G/card-holder.txt)
  if [[ $l == *"HELD by gamemem"* ]]; then s=$(date -u -d "${l%% *}" +%s); [ $(date +%s) -ge $((s + 5400)) ] && [ $s -ge $(date -u -d "2026-12-27 00:00" +%s) ] && break; fi
  sleep 30
done
echo "$(date -u +%FT%TZ) joining the queue for the card, holder: $(cat $G/card-holder.txt)" >> run.log
exec $G/turn.sh inputs now bash run.sh wide rel512
