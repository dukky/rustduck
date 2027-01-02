#!/bin/bash
# the trainer for net_scale.py, which gives its reference net no switch for pawn pairs
exec ~/agent-runs/rel-shared/bin/nnue-trainer "$@" --pawn-pairs near
