#!/bin/bash
# pin.sh: after the last check: what the arm reads and runs, by sum, into inputs.sha
cd ~/agent-runs/rel-shared || exit 1; X=~/agent-runs/pawn-pairs/run/pairs-s2; N=~/agent-runs/net-data
sha256sum bin/nnue-trainer bin/nnue-trainer-cuda bin/np-trainer bin/commit ~/agent-runs/rel-full/warm1024/net/net.bin $N/arms/control $N/counts.txt ~/rustduck-data/val-g13.bin ~/rustduck-data/val-g19.bin \
  $X/net.bin $X/net.bin.rel $X/val.txt ~/agent-runs/pawn-pairs/join.py ~/agent-runs/pawn-pairs/src/scripts/net_pack.py check.sh run.sh arms.txt judge.sh judge.py games.sh agree.sh trainer-pp.sh > inputs.sha; wc -l inputs.sha
