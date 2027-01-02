#!/bin/bash
set -eu
cd tmp/ens
name=$1
seed=$2
shift 2
./trainer train --data train.bin --out "$name.bin" --hidden 128 --buckets 8 --head pairwise-skip --epochs 2 --batch 4096 --lr .002 --lr-end .0001 --lambda .5 --threads "${THREADS:-2}" --seed "$seed" "$@" >"$name.log" 2>&1
tail -3 "$name.log"
