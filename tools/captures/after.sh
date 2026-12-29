#!/bin/bash
# held-out losses, then the standard sets, engine check and bench (rescore/net_alone_after.sh, which logs to rescore/arm.log)
cd ~/agent-runs/captures; l=
for v in captures quiet; do x=$(~/agent-runs/net-data/bin/nd-eval eval --net run/net.bin --val heldout-$v.bin --buckets 8 --king-buckets kb64-a --threads 2 | grep -oE 'loss [0-9.]+' | tail -1 | cut -c6-); l="$l heldout-$v=$x"; done
bash ~/agent-runs/rescore/net_alone_after.sh $PWD/run/net.bin captures-s1
echo "$(grep 'ARM captures-s1' ~/agent-runs/rescore/arm.log | tail -1)$l AFTER_END" >> arm.log
