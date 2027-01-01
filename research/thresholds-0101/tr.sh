#!/bin/bash
# tr.sh OUT SIZE SEED ARGS...: fine-tunes the shipped net
out=$1 size=$2 seed=$3; shift 3
exec nice ./trn train --hidden 1024 --buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512 --rel-clip 127 --init ship.bin --out $out --mirror --lambda 0.5 --wdl-skip 4 --lr ${LR:-2e-5} --lr-end 1e-6 --wd 0 --epochs 1 --epoch-size $size --threads ${TH:-2} --shuffle-buffer 2097152 --seed $seed "$@"
