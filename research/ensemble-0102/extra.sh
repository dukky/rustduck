#!/bin/bash
set -eu
for seed in 1 2 3; do
    RD_SPLIT_TARGET=1 RD_AUX=.25 bash "${TRAIN:-research/ensemble-0102/train.sh}" "special$seed" "$seed"
done
