#!/bin/bash
# commit-check: no training: pin.sh: notes the sums of everything a run reads; run.sh refuses when one has changed
cd "${NPDIR:-$HOME/agent-runs/net-pairs}" || exit 1
sha256sum bin16/nnue-trainer bin16/nnue-trainer-cuda ~/agent-runs/pairs-files/bin16/nnue-trainer-cuda ~/agent-runs/rel-full/warm1024/net/net.bin ~/agent-runs/net-data/arms/control ~/agent-runs/net-data/counts.txt \
  ~/agent-runs/net-inputs/sm.dat ~/rustduck-data/val-g13.bin check.sh run.sh arms.txt > inputs.sha && echo PINNED
