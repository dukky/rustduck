#!/bin/bash
# scratch.sh NAME SEED FLAGS...: trains a 128-column net from nothing as cheap-inputs did (100 million positions), then both losses, to scratch.tsv
cd ~/disc; mkdir -p scratch blocks; T=${DT:-target/release/nnue-trainer}; n=$1; s=$2; shift 2; o=scratch/$n-s$s
$T train --data data/train --out $o.bin --checkpoint /dev/null --hidden 128 --buckets 8 --king-buckets kb8m --factorise --head pairwise-skip --mirror --epochs 1 --epoch-size 100000000 --lr 1e-3 --lr-end 1e-5 --lambda 0.5 --wdl-skip 4 --seed $s --threads 4 --shuffle-buffer 8388608 --ft-clip 0.498039 "$@" > $o.log 2>&1 || { echo "FAILED $n"; tail -3 $o.log; exit 1; }
l=""; for v in H val-g13; do l="$l	$($T eval --net $o.bin --val data/$v.bin --buckets 8 --king-buckets kb8m --head pairwise-skip --lambda 0.5 --best-scale --threads 4 --blocks blocks/scratch-$n-s$s.${v:0:1} "$@" 2>/dev/null | grep -oE 'loss [0-9.]+ mean' | tail -1 | cut -d' ' -f2)"; done
printf '%s\t%s%s\n' $n $s "$l" | tee -a scratch.tsv; rm -f $o.e1.bin $o.e1.bin.rel
