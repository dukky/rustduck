#!/bin/bash
# commit-check: checks of the trainer and two small nets, no big net: each under 3 minutes in a turn of its own
# turns.sh "COMMAND" ...
cd ~/agent-runs/rel-shared
for p in "$@"; do n=$(echo $p | tr -c 'a-z0-9\n' _); ~/agent-runs/gpu-search/turn.sh rel-shared-$n now timeout -k 10 178 bash $p > $n.out 2>&1; echo "$(date -u +%T) $n $(tail -1 $n.out)" >> turns.log; sleep 35; done; echo "$(date -u +%T) TURNS_END" >> turns.log
