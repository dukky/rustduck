#!/bin/bash
# ft.sh NET MILLIONS LAYOUT...: NET (1,024 wide, attack inputs, pawn pairs) projected onto each layout, trained on for MILLIONS positions, losses to ft.tsv.
# commit-check: owner's question on input buckets, one server, inside its window
cd ~/buckets; n=$1 m=$2; shift 2; R="--rel full --rel-width 512 --rel-clip 127 --pawn-pairs near"; mkdir -p ft
for l in "$@"; do
  o=ft/$n-$l-$m
  bin/t16 remap --net nets/$n.bin --from kb64-a --king-buckets file:lay/$l --buckets 8 --head pairwise-skip --data data/H.bin --out $o-0.bin $R > $o.map 2>&1 || { echo "FAILED map $l"; continue; }
  s=$SECONDS
  bin/t16 train --data data/train --init $o-0.bin --out $o.bin --hidden 1024 --buckets 8 --king-buckets file:lay/$l --factorise --head pairwise-skip --mirror --epochs 1 --epoch-size ${m}000000 --checkpoint /dev/null --lr ${LR:-1e-4} --lr-end 1e-6 \
    --lambda 0.5 --wdl-skip 4 --seed 1 --threads 6 --shuffle-buffer 8388608 --half $R > $o.log 2>&1 || { echo "FAILED train $l $(tail -1 $o.log)"; continue; }
  t=$((SECONDS - s)); rm -f $o.e1.bin $o.e1.bin.rel $o-0.bin $o-0.bin.rel
  for v in val-g13 val-g19 val-t80-mar; do echo -e "$n\t$l\t$m\t$v\t$(bin/t16 eval --net $o.bin --val data/$v.bin --buckets 8 --king-buckets file:lay/$l --head pairwise-skip --lambda 0.5 --best-scale --threads 6 $R 2>/dev/null | tail -1)\t$t" | tee -a ft.tsv; done
  rm -f $o.bin $o.bin.rel
done
