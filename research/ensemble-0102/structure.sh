#!/bin/bash
set -eu
train=${TRAIN:-research/ensemble-0102/train.sh}
export RD_SEPARATE=1
for seed in "${@}"; do
    if [[ "$seed" == 2 ]]; then
        RD_AUX=.25 bash "$train" "both$seed" "$seed"
        RD_AUX=0 bash "$train" "mask$seed" "$seed"
    else
        RD_AUX=0 bash "$train" "mask$seed" "$seed"
        RD_AUX=.25 bash "$train" "both$seed" "$seed"
    fi
done
