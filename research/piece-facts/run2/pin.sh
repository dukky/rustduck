#!/bin/bash
# commit-check: no training: pin.sh: notes the sums of everything a run reads; run.sh refuses when one has changed
cd ~/agent-runs/piece-narrow || exit 1
F=~/agent-runs/pairs-files
sha256sum bin16/nnue-trainer bin16/nnue-trainer-cuda bin16/engine-tests-native bin16/engine-tests-haswell ~/agent-runs/rel-full/warm1024/net/net.bin ~/agent-runs/net-data/arms/control ~/agent-runs/net-data/counts.txt \
  ~/agent-runs/net-inputs/cmp2.py ~/agent-runs/net-inputs/sm.dat ~/rustduck-data/val-g13.bin $F/bin16/nnue-trainer-cuda $F/run/pf-s2/net.bin $F/run/pf-s2/net.bin.rel $F/run/pf-s2/val.txt $F/run/pf-s2/done.txt rf.py pad.py \
  check.sh run.sh agree.sh agree.py join.py packcmp.py bound.sh mask.py nonzero.py arms.txt src/scripts/net_pack.py > inputs.sha && echo PINNED
