#!/bin/bash
set -eu
train=research/ensemble-0102/train.sh
for job in random1 fixed2 random2 base2 base3 random3 fixed3; do
  case "$job" in
    fixed*) RD_AUX=.25 bash "$train" "$job" "${job: -1}" ;;
    random*) RD_SHUFFLE=1 RD_AUX=.25 bash "$train" "$job" "${job: -1}" ;;
    base*) bash "$train" "$job" "${job: -1}" ;;
  esac
done
